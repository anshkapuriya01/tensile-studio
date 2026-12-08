#!/usr/bin/env python3
"""audit.py — high-signal security scanner for (AI-generated) web projects.

Stdlib only. Scans a project folder for the failure patterns seen in real
vibe-coded app incidents: leaked secrets, client-exposed env vars, tracked .env
files, wildcard CORS, XSS sinks, eval, string-built SQL, unauthenticated
Next.js route handlers / server actions, Supabase service_role in client code,
disabled TLS verification, debug mode, open Firebase rules, tables without RLS,
unverified webhooks, LLM endpoints without rate limits, and (with --online)
npm/PyPI dependencies that do not exist (hallucinated / slopsquat-able names).

Usage:
  python3 audit.py PROJECT_DIR                # human summary
  python3 audit.py PROJECT_DIR --json         # JSON on stdout, summary on stderr
  python3 audit.py PROJECT_DIR --online       # also check deps exist on npm / PyPI
  python3 audit.py PROJECT_DIR --fail-on medium
Exit codes: 0 = no findings at/above the fail level (default HIGH), 1 = findings, 2 = usage error.
Suppress a reviewed line with a trailing comment containing `audit: ignore`.
Only run against projects you own or are authorised to review.
"""
from __future__ import annotations

import argparse
import base64
import json
import os
import re
import subprocess
import sys
import urllib.error
import urllib.parse
import urllib.request
from dataclasses import dataclass, asdict, field
from typing import Callable, Iterable

SEVERITY_ORDER = {"HIGH": 3, "MEDIUM": 2, "LOW": 1}

SKIP_DIRS = {
    "node_modules", ".git", ".next", ".nuxt", ".svelte-kit", ".output", "dist", "build", "out",
    "coverage", ".venv", "venv", "env", "__pycache__", ".turbo", ".vercel", ".netlify", "vendor",
    "target", "Pods", ".cache", ".parcel-cache", ".pytest_cache", ".mypy_cache", ".idea", ".vscode",
}
BUILD_DIRS = {".next", "dist", "build", "out", ".output"}
CODE_EXT = {".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".vue", ".svelte", ".astro", ".py", ".html"}
JS_EXT = {".js", ".jsx", ".ts", ".tsx", ".mjs", ".cjs", ".vue", ".svelte", ".astro"}
TEXT_EXT = CODE_EXT | {".json", ".yml", ".yaml", ".toml", ".rules", ".sql", ".sh", ".env", ".txt",
                       ".ini", ".cfg", ".conf", ".rb", ".go", ".php", ".java", ".kt", ".swift", ".md", ".xml", ".properties"}
MAX_BYTES = 1_500_000


@dataclass
class Finding:
    rule: str
    severity: str
    file: str
    line: int
    message: str
    fix: str
    snippet: str = ""


@dataclass
class Report:
    root: str
    findings: list[Finding] = field(default_factory=list)
    files_scanned: int = 0

    def add(self, *a, **k):
        self.findings.append(Finding(*a, **k))


# ---------------------------------------------------------------- secrets

SECRET_PATTERNS: list[tuple[str, str, re.Pattern, str]] = [
    ("secret-private-key", "HIGH", re.compile(r"-----BEGIN (?:RSA |EC |DSA |OPENSSH |PGP |ENCRYPTED )?PRIVATE KEY-----"),
     "Private key committed"),
    ("secret-aws-access-key", "HIGH", re.compile(r"\b(?:AKIA|ASIA)[0-9A-Z]{16}\b"), "AWS access key ID"),
    ("secret-stripe-live", "HIGH", re.compile(r"\b(?:sk|rk)_live_[0-9A-Za-z]{20,}\b"), "Stripe live secret/restricted key"),
    ("secret-stripe-test", "MEDIUM", re.compile(r"\b(?:sk|rk)_test_[0-9A-Za-z]{20,}\b"), "Stripe test secret key"),
    ("secret-stripe-webhook", "HIGH", re.compile(r"\bwhsec_[0-9A-Za-z]{20,}\b"), "Stripe webhook signing secret"),
    ("secret-anthropic", "HIGH", re.compile(r"\bsk-ant-[A-Za-z0-9]+-[A-Za-z0-9_\-]{20,}"), "Anthropic API key"),
    ("secret-openai", "HIGH", re.compile(r"\bsk-(?!ant-)(?:proj-|svcacct-|admin-)?[A-Za-z0-9_\-]{20,}"), "OpenAI-style API key"),
    ("secret-github", "HIGH", re.compile(r"\b(?:gh[pousr]_[A-Za-z0-9]{36,}|github_pat_[A-Za-z0-9_]{22,})"), "GitHub token"),
    ("secret-slack", "HIGH", re.compile(r"\bxox[abposr]-[A-Za-z0-9-]{10,}"), "Slack token"),
    ("secret-sendgrid", "HIGH", re.compile(r"\bSG\.[A-Za-z0-9_\-]{22}\.[A-Za-z0-9_\-]{43}\b"), "SendGrid API key"),
    ("secret-supabase-secret", "HIGH", re.compile(r"\bsb_secret_[A-Za-z0-9_\-]{20,}"), "Supabase secret key"),
    ("secret-google-api-key", "LOW", re.compile(r"\bAIza[0-9A-Za-z_\-]{35}\b"),
     "Google API key (Firebase web keys are public by design — make sure rules/key restrictions protect data)"),
]
JWT_RE = re.compile(r"\beyJ[A-Za-z0-9_\-]{8,}\.eyJ[A-Za-z0-9_\-]{8,}\.[A-Za-z0-9_\-]{8,}")
DB_URL_RE = re.compile(r"\b(?:postgres(?:ql)?|mysql|mongodb(?:\+srv)?|redis)://[^\s:/'\"]+:([^\s@'\"]{4,})@")
GENERIC_SECRET_RE = re.compile(
    r"""(?i)\b([A-Za-z0-9_]*(?:password|passwd|secret|api_?key|access_?token|auth_?token|private_?key))\b["']?\s*[:=]\s*["']([^"'\s]{8,})["']""")
PLACEHOLDER_RE = re.compile(r"(?i)(your|example|changeme|placeholder|dummy|sample|xxxx|\*\*\*|<|\$\{|process\.env|os\.environ|getenv|import\.meta|test|fake|redacted|todo)")


def redact(s: str) -> str:
    return s[:6] + "…" + f"({len(s)} chars)" if len(s) > 8 else "…"


def jwt_role(token: str) -> str | None:
    try:
        payload = token.split(".")[1]
        payload += "=" * (-len(payload) % 4)
        data = json.loads(base64.urlsafe_b64decode(payload))
        return data.get("role") if isinstance(data, dict) else None
    except Exception:
        return None


# ---------------------------------------------------------------- helpers

def is_client_file(rel: str, text: str) -> bool:
    """Heuristic: does this file end up in the browser bundle?"""
    p = rel.replace("\\", "/")
    ext = os.path.splitext(p)[1]
    if ext not in JS_EXT and ext != ".html":
        return False
    if re.search(r"^\s*['\"]use client['\"]", text, re.M):
        return True
    if re.search(r"(^|/)(pages/api|app/api|server|api|functions|supabase/functions|scripts|lib/server|backend)/", p):
        return False
    if re.search(r"(^|/)route\.(t|j)sx?$|(^|/)middleware\.(t|j)s$|\.server\.(t|j)sx?$|(^|/)actions?\.(t|j)s$", p):
        return False
    if re.search(r"^\s*['\"]use server['\"]", text, re.M):
        return False
    if ext in {".jsx", ".tsx", ".vue", ".svelte", ".html"}:
        return True
    return bool(re.search(r"(^|/)(components|hooks|public|client|frontend|src/(pages|views|app|lib|utils|services))/", p))


def read_text(path: str) -> str:
    with open(path, encoding="utf-8", errors="ignore") as fh:
        return fh.read()


def strip_line_comment(line: str, ext: str) -> str:
    s = line.lstrip()
    if ext == ".py":
        return "" if s.startswith("#") else line
    if s.startswith("//") or s.startswith("*") or s.startswith("/*"):
        return ""
    return line


def iter_files(root: str, include_build: bool) -> Iterable[str]:
    skip = SKIP_DIRS - (BUILD_DIRS if include_build else set())
    for dirpath, dirnames, filenames in os.walk(root):
        dirnames[:] = [d for d in dirnames if d not in skip]
        for fn in filenames:
            path = os.path.join(dirpath, fn)
            ext = os.path.splitext(fn)[1].lower()
            if ext in TEXT_EXT or fn.startswith(".env") or fn in {"Dockerfile", "firestore.rules", "storage.rules"}:
                try:
                    if os.path.getsize(path) <= MAX_BYTES:
                        yield path
                except OSError:
                    continue


# ---------------------------------------------------------------- line rules
# (rule, severity, regex, extensions or None for all code, message, fix)
LineRule = tuple[str, str, re.Pattern, set | None, str, str]

LINE_RULES: list[LineRule] = [
    ("cors-wildcard", "MEDIUM", re.compile(r"""origin\s*:\s*['"]\*['"]|cors\(\s*\)|Access-Control-Allow-Origin['"]?\s*[,:]\s*['"]\*['"]"""), JS_EXT,
     "CORS allows any origin", "Use an explicit allow-list of origins; never combine * with credentials"),
    ("cors-reflect-any", "HIGH", re.compile(r"""origin\s*:\s*(?:true\b|\(\s*\w*\s*,\s*(?:cb|callback)\s*\)\s*=>\s*(?:cb|callback)\(\s*null\s*,\s*true\s*\))"""), JS_EXT,
     "CORS reflects every Origin (any site can make credentialed requests)", "Check the Origin against an allow-list"),
    ("cors-wildcard", "MEDIUM", re.compile(r"""allow_origins\s*=\s*\[\s*['"]\*['"]\s*\]|CORS_(?:ORIGIN_)?ALLOW_ALL(?:_ORIGINS)?\s*=\s*True|CORS\(\s*app\s*\)|Access-Control-Allow-Origin['"]?\s*[\],:=]\s*['"]\*['"]"""), {".py"},
     "CORS allows any origin", "Set allow_origins / CORS_ALLOWED_ORIGINS to your real front-end origins"),
    ("xss-dangerously-set-inner-html", "MEDIUM", re.compile(r"dangerouslySetInnerHTML\s*=\s*\{\{\s*__html\s*:\s*(?!\s*(?:DOMPurify|purify|sanitize|sanitizeHtml|xss\()|\s*['\"`][^$'\"`]*['\"`]\s*\}\})"), JS_EXT,
     "Unsanitised HTML rendered with dangerouslySetInnerHTML (XSS)", "Render as text, or wrap with DOMPurify.sanitize()"),
    ("xss-inner-html", "MEDIUM", re.compile(r"\.(?:innerHTML|outerHTML)\s*\+?=\s*(?!\s*['\"][^'\"]*['\"]\s*;?\s*$)(?!\s*[A-Z][A-Z0-9_]*\s*;?\s*$)(?!\s*DOMPurify)|\bdocument\.write\s*\(|insertAdjacentHTML\s*\(\s*['\"]\w+['\"]\s*,\s*(?!['\"])"), JS_EXT,
     "Dynamic HTML assigned to innerHTML/document.write (DOM XSS)", "Use textContent, or sanitise with DOMPurify"),
    ("xss-template-unescaped", "MEDIUM", re.compile(r"\bv-html\s*=|\{@html\s|\|\s*safe\b|\bmark_safe\s*\(|\bMarkup\s*\("), None,
     "Template output marked safe / raw HTML (XSS if user-controlled)", "Keep auto-escaping; sanitise (nh3/bleach/DOMPurify) if HTML is required"),
    ("ssti-render-template-string", "HIGH", re.compile(r"render_template_string\s*\(\s*f['\"]|render_template_string\s*\([^)]*\+|Template\s*\(\s*f['\"]"), {".py"},
     "User data inside a template source (server-side template injection)", "Pass data as variables: render_template_string('{{ x }}', x=value)"),
    ("eval", "HIGH", re.compile(r"(?<![\.\w])eval\s*\(\s*(?!['\"`][^'\"`]*['\"`]\s*\))|\bnew\s+Function\s*\(|\bset(?:Timeout|Interval)\s*\(\s*['\"`]"), JS_EXT,
     "eval / new Function executes strings as code", "Remove eval; parse data with JSON.parse or use a lookup table"),
    ("eval", "HIGH", re.compile(r"(?<![\.\w])(?:eval|exec)\s*\(\s*(?!['\"][^'\"]*['\"]\s*\))"), {".py"},
     "eval/exec on a non-literal", "Use ast.literal_eval or explicit parsing"),
    ("sql-string-built", "HIGH", re.compile(r"""\b(?:query|execute|raw|run|all|get|prepare|\$queryRawUnsafe|\$executeRawUnsafe|queryRawUnsafe|executeRawUnsafe|sql)\s*\(\s*`[^`]*\b(?:SELECT|INSERT|UPDATE|DELETE|FROM|WHERE)\b[^`]*\$\{""", re.I), JS_EXT,
     "SQL built with a template literal (SQL injection)", "Use parameters: db.query('... WHERE id = $1', [id]) or Prisma's tagged $queryRaw``"),
    ("sql-string-built", "HIGH", re.compile(r"""\b(?:query|execute|raw)\s*\(\s*['"][^'"]*\b(?:SELECT|INSERT|UPDATE|DELETE|WHERE)\b[^'"]*['"]\s*\+""", re.I), JS_EXT,
     "SQL built with string concatenation (SQL injection)", "Use parameterised queries"),
    ("sql-unsafe-raw", "MEDIUM", re.compile(r"\$(?:queryRawUnsafe|executeRawUnsafe)\s*\("), JS_EXT,
     "Prisma *Unsafe raw query", "Prefer the tagged $queryRaw`...` template, which parameterises values"),
    ("sql-string-built", "HIGH", re.compile(r"""\b(?:execute|executemany|executescript|raw|text|read_sql(?:_query)?)\s*\(\s*(?:f['"]|['"][^'"]*\b(?:SELECT|INSERT|UPDATE|DELETE|WHERE)\b[^'"]*['"]\s*(?:%|\+|\.format\())""", re.I), {".py"},
     "SQL built with f-string/format/concatenation (SQL injection)", "cursor.execute('... WHERE id = %s', (id,)) or ORM filters"),
    ("tls-verify-disabled", "HIGH", re.compile(r"rejectUnauthorized\s*:\s*false|NODE_TLS_REJECT_UNAUTHORIZED['\"]?\s*\]?\s*=\s*['\"]?0|strictSSL\s*:\s*false"), None,
     "TLS certificate verification disabled (MITM)", "Remove it; trust the right CA instead (NODE_EXTRA_CA_CERTS)"),
    ("tls-verify-disabled", "HIGH", re.compile(r"\bverify\s*=\s*False\b|ssl\._create_unverified_context|CERT_NONE"), {".py"},  # audit: ignore (rule definition)
     "TLS certificate verification disabled (MITM)", "Remove the disabled verification; pass verify='/path/ca.pem' if needed"),
    ("debug-enabled", "HIGH", re.compile(r"^\s*DEBUG\s*=\s*True\b|\.run\([^)]*debug\s*=\s*True|FLASK_DEBUG\s*=\s*['\"]?1"), {".py", ".env", ".toml", ".ini", ".cfg"},
     "Debug mode on (stack traces, Werkzeug debugger = remote code execution)", "DEBUG = os.environ.get('DEBUG') == '1' and keep it off in production"),
    ("debug-enabled", "MEDIUM", re.compile(r"^\s*(?:APP_DEBUG|DEBUG)\s*=\s*(?:true|1)\s*$", re.I), {".env"},
     "Debug flag enabled in env file", "Disable debug in production env"),
    ("verbose-errors", "MEDIUM", re.compile(r"(?:res\.(?:json|send|status\(\s*\d+\s*\)\.(?:json|send))|Response\.json|NextResponse\.json)\s*\([^)]*\b(?:err|error|e)\.(?:stack|message)\b"), JS_EXT,
     "Error details/stack returned to the client", "Log the error server-side; return a generic message and an error ID"),
    ("verbose-errors", "MEDIUM", re.compile(r"traceback\.format_exc\(\)|return\s+(?:jsonify|JSONResponse|Response)\([^)]*str\(\s*e\s*\)"), {".py"},
     "Exception details returned to the client", "Log server-side; return a generic error"),
    ("mass-assignment", "MEDIUM", re.compile(r"\.(?:create|update|updateMany|upsert|insert|findOneAndUpdate|updateOne)\s*\((?:\s*|.*\bdata\s*:\s*)(?:req\.body|body|await\s+req(?:uest)?\.json\(\))\s*[,})]|new\s+[A-Z]\w*\(\s*req\.body\s*\)|Object\.assign\(\s*\w+\s*,\s*req\.body\s*\)"), JS_EXT,
     "Request body written straight to the database (mass assignment: role, isAdmin, ownerId…)", "Validate with an allow-list schema (zod .strict()/pick) before writing"),
    ("mass-assignment", "MEDIUM", re.compile(r"\(\s*\*\*\s*(?:request\.(?:json|data|form|get_json\(\))|data|payload|body)\s*\)|setattr\(\s*\w+\s*,\s*k\s*,\s*v\s*\)"), {".py"},
     "Request data unpacked into a model (mass assignment)", "Use a serializer/pydantic model with explicit fields (extra='forbid')"),
    ("jwt-no-verify", "HIGH", re.compile(r"verify_signature['\"]?\s*:\s*False|algorithms\s*=\s*\[[^\]]*['\"]none['\"]|algorithms\s*:\s*\[[^\]]*['\"]none['\"]|ignoreExpiration\s*:\s*true", re.I), None,
     "JWT accepted without signature/expiry verification or with alg none", "Verify with a pinned algorithm, audience, issuer and exp"),
    ("jwt-decode-unverified", "MEDIUM", re.compile(r"\bjwt\.decode\s*\(\s*\w+\s*\)|jwtDecode\s*\("), JS_EXT,
     "JWT decoded without verification (fine for display, never for authorisation)", "Use jwt.verify(token, key, { algorithms: [...] }) on the server"),
    ("weak-password-hash", "MEDIUM", re.compile(r"(?i)(?:createHash\(\s*['\"](?:md5|sha1)['\"]\)|hashlib\.(?:md5|sha1)\().*pass|pass\w*.*(?:createHash\(\s*['\"](?:md5|sha1)['\"]\)|hashlib\.(?:md5|sha1)\()"), None,
     "Password hashed with MD5/SHA1", "Use argon2id or bcrypt"),
    ("insecure-random-token", "MEDIUM", re.compile(r"(?i)(?:token|secret|otp|reset|session)\w*\s*[:=].*Math\.random\(\)|(?:token|secret|otp|reset)\w*\s*=.*\brandom\.(?:random|randint|choice)\("), None,
     "Security token generated with a non-cryptographic RNG", "Use crypto.randomBytes / crypto.randomUUID / secrets.token_urlsafe"),
    ("insecure-deserialization", "HIGH", re.compile(r"\bpickle\.loads?\(|\byaml\.load\(\s*[^)]*(?<!SafeLoader)\)|\bunserialize\s*\(|marshal\.loads\("), None,
     "Unsafe deserialization (remote code execution with crafted input)", "Use JSON / yaml.safe_load; sign anything stored client-side"),
    ("command-injection", "HIGH", re.compile(r"\b(?:exec|execSync)\s*\(\s*(?:`[^`]*\$\{|[^'\"`)][^)]*\+)|shell\s*:\s*true"), JS_EXT,
     "Shell command built from variables (command injection)", "Use execFile/spawn with an argument array and no shell"),
    ("command-injection", "HIGH", re.compile(r"\bos\.system\s*\(\s*(?:f['\"]|[^'\")]+\+)|subprocess\.\w+\([^)]*shell\s*=\s*True|\bos\.popen\s*\(\s*f['\"]"), {".py"},
     "Shell command built from variables (command injection)", "subprocess.run([...], shell=False) with validated args"),
    ("prompt-injection-system", "MEDIUM", re.compile(r"""role\s*:\s*['"]system['"]\s*,\s*content\s*:\s*`[^`]*\$\{[^}]*(?:req|body|input|query|message|user|prompt)"""), JS_EXT,
     "User input interpolated into the system prompt (prompt injection)", "Keep user text in the user role; treat model output as untrusted; limit tool permissions"),
    ("open-redirect", "MEDIUM", re.compile(r"\b(?:res\.redirect|redirect|NextResponse\.redirect)\s*\(\s*(?:req\.query\.\w+|searchParams\.get\(\s*['\"](?:next|redirect|url|return\w*|callback\w*)['\"]\s*\))"), JS_EXT,
     "Redirect target taken from the request (open redirect)", "Allow only same-site relative paths (starts with '/' and not '//')"),
    ("open-redirect", "MEDIUM", re.compile(r"\bredirect\s*\(\s*request\.(?:args|GET|query_params)\.get\(\s*['\"](?:next|url|redirect\w*|return\w*)['\"]"), {".py"},
     "Redirect target taken from the request (open redirect)", "Validate with url_has_allowed_host_and_scheme or allow relative paths only"),
]

CLIENT_ENV_RE = re.compile(r"\b((?:NEXT_PUBLIC_|VITE_|REACT_APP_|EXPO_PUBLIC_|NUXT_PUBLIC_|PUBLIC_|GATSBY_)[A-Z0-9_]+)")
CLIENT_ENV_HIGH = re.compile(r"SECRET|SERVICE_ROLE|SERVICE_KEY|PRIVATE|PASSWORD|PASSWD|OPENAI|ANTHROPIC|GEMINI|GROQ|MISTRAL|REPLICATE|DATABASE_URL|DB_URL|POSTGRES|MONGO|STRIPE_SK|SK_LIVE|WEBHOOK|ADMIN|RESEND|SENDGRID|TWILIO_AUTH|AWS_SECRET")
CLIENT_ENV_OK = re.compile(r"PUBLISHABLE|ANON|PUBLIC_KEY|SITE_KEY|MAPS|MEASUREMENT|_URL$|_DOMAIN$|PROJECT_ID|APP_ID|SENDER_ID|BUCKET|POSTHOG|SENTRY_DSN|PK_")


def scan_text(rep: Report, rel: str, text: str) -> None:
    ext = os.path.splitext(rel)[1].lower()
    base = os.path.basename(rel)
    if base.startswith(".env"):
        ext = ".env"
    client = is_client_file(rel, text)
    lines = text.splitlines()
    is_doc = ext in {".md", ".txt"}
    for i, line in enumerate(lines, 1):
        if "audit: ignore" in line or "audit:ignore" in line:
            continue
        # secrets: every text file
        hit = False
        for rule, sev, rx, msg in SECRET_PATTERNS:
            m = rx.search(line)
            if m:
                s = sev if not client or sev == "LOW" else "HIGH"
                where = " in client-side code" if client else ""
                rep.add(rule, s, rel, i, f"{msg}{where}: {redact(m.group(0))}",
                        "Move to a server-side env var, rotate the key (it is already leaked), add the file to .gitignore")
                hit = True
                break
        for m in JWT_RE.finditer(line):
            role = jwt_role(m.group(0))
            if role == "service_role":
                rep.add("supabase-service-role-key", "HIGH", rel, i,
                        "Supabase service_role JWT hard-coded (bypasses Row Level Security)" + (" in client-side code" if client else ""),
                        "Delete it from the code, rotate it in Supabase, use it only in server code from env")
                hit = True
        m = DB_URL_RE.search(line)
        if m and not PLACEHOLDER_RE.search(m.group(1)):
            rep.add("secret-database-url", "HIGH", rel, i, "Database URL with an inline password",
                    "Load DATABASE_URL from the environment; rotate the password")
            hit = True
        if not hit and not is_doc and ext not in {".json"}:
            m = GENERIC_SECRET_RE.search(line)
            if m and not PLACEHOLDER_RE.search(m.group(2)) and not PLACEHOLDER_RE.search(m.group(1)) and ext != ".env":
                rep.add("secret-generic", "MEDIUM", rel, i, f"Hard-coded credential in {m.group(1)}: {redact(m.group(2))}",
                        "Read it from the environment / a secret manager")
        if is_doc:
            continue
        # client-exposed env vars
        if ext in JS_EXT or ext == ".env" or base in {"next.config.js", "next.config.mjs", "next.config.ts", "vite.config.ts", "vite.config.js"}:
            for m in CLIENT_ENV_RE.finditer(line):
                name = m.group(1)
                if CLIENT_ENV_OK.search(name):
                    continue
                if CLIENT_ENV_HIGH.search(name):
                    rep.add("client-env-secret", "HIGH", rel, i,
                            f"{name} uses a client-exposed prefix — it is inlined into the browser bundle",
                            "Rename without the public prefix and use it only in server code / a backend route; rotate the value")
        # Supabase service role from client code
        if client and re.search(r"service_role|SERVICE_ROLE|serviceRole|sb_secret_", line) and not CLIENT_ENV_RE.search(line):
            rep.add("supabase-service-role-client", "HIGH", rel, i,
                    "Supabase service role used in client-side code (full database access for every visitor)",
                    "Use the anon/publishable key in the browser and enforce RLS; keep service role on the server")
        code_line = strip_line_comment(line, ext)
        if not code_line.strip():
            continue
        for rule, sev, rx, exts, msg, fix in LINE_RULES:
            if exts is not None and ext not in exts:
                continue
            if exts is None and ext not in CODE_EXT and ext not in {".env", ".yml", ".yaml", ".json"}:
                continue
            if rx.search(code_line):
                rep.add(rule, sev, rel, i, msg, fix, code_line.strip()[:160])


# ---------------------------------------------------------------- file-level rules

AUTH_MARKERS = re.compile(
    r"\b(?:auth\s*\(|getServerSession|getSession|currentUser|getUser\s*\(|auth\.getUser|requireAuth|requireUser|withAuth|"
    r"verifyToken|jwt\.verify|jwtVerify|verifyIdToken|getToken\s*\(|clerkClient|auth\(\)\.protect|isAuthenticated|"
    r"validateRequest|lucia|getKindeServerSession|withApiAuthRequired|getAuth\s*\(|ensureAuth|checkAuth|authorize|"
    r"x-api-key|authorization|CRON_SECRET|constructEvent|verifySignature|verifyWebhook|Webhook\(|timingSafeEqual|svix|"
    r"login_required|permission_classes|Depends\(\s*get_current|IsAuthenticated)", re.I)
RATE_LIMIT_MARKERS = re.compile(r"rate.?limit|ratelimit|limiter|throttle|Ratelimit|upstash|slowapi|quota", re.I)
LLM_CALL = re.compile(r"chat\.completions\.create|responses\.create|messages\.create|generateText\s*\(|streamText\s*\(|generateObject\s*\(|new\s+OpenAI\s*\(|new\s+Anthropic\s*\(|ChatOpenAI|GoogleGenerativeAI|openai\.ChatCompletion|client\.chat\.")
MUTATING = re.compile(r"export\s+(?:async\s+)?(?:function\s+|const\s+)(POST|PUT|PATCH|DELETE)\b")
ANY_HANDLER = re.compile(r"export\s+(?:async\s+)?(?:function\s+|const\s+)(GET|POST|PUT|PATCH|DELETE)\b|export\s+default\s+(?:async\s+)?function")
PUBLIC_ROUTE_HINT = re.compile(r"(^|/)(health|healthz|status|og|opengraph-image|sitemap|robots|public|auth/\[|auth/callback|\[\.\.\.nextauth\]|login|signup|register)(/|\.|$)", re.I)


def first_line_matching(text: str, rx: re.Pattern) -> int:
    for i, l in enumerate(text.splitlines(), 1):
        if rx.search(l):
            return i
    return 1


def scan_file_level(rep: Report, rel: str, text: str) -> None:
    p = rel.replace("\\", "/")
    ext = os.path.splitext(p)[1].lower()
    base = os.path.basename(p)
    is_route = bool(re.search(r"(^|/)app/(.*/)?route\.(t|j)sx?$", p)) or bool(re.search(r"(^|/)pages/api/.*\.(t|j)sx?$", p))
    if is_route and ANY_HANDLER.search(text):
        is_webhook = "webhook" in p.lower()
        if is_webhook:
            if re.search(r"stripe", text, re.I) and "constructEvent" not in text:
                rep.add("webhook-unverified", "HIGH", rel, first_line_matching(text, ANY_HANDLER),
                        "Stripe webhook handled without signature verification (anyone can fake 'payment succeeded')",
                        "stripe.webhooks.constructEvent(rawBody, req.headers['stripe-signature'], STRIPE_WEBHOOK_SECRET)")
            elif not AUTH_MARKERS.search(text):
                rep.add("webhook-unverified", "HIGH", rel, first_line_matching(text, ANY_HANDLER),
                        "Webhook endpoint with no signature/secret check", "Verify the provider's HMAC signature with a timing-safe compare")
        elif not AUTH_MARKERS.search(text) and not PUBLIC_ROUTE_HINT.search(p):
            m = MUTATING.search(text)
            if m:
                rep.add("route-missing-auth", "HIGH", rel, first_line_matching(text, MUTATING),
                        f"Route handler {m.group(1)} has no authentication/authorization check",
                        "Get the session in the handler, return 401 if absent, and scope DB queries to the user")
            else:
                rep.add("route-missing-auth", "MEDIUM", rel, first_line_matching(text, ANY_HANDLER),
                        "Route handler has no authentication check (OK only if the data is truly public)",
                        "Confirm it is public; otherwise check the session and ownership")
        if LLM_CALL.search(text) and not RATE_LIMIT_MARKERS.search(text):
            rep.add("llm-no-rate-limit", "MEDIUM", rel, first_line_matching(text, LLM_CALL),
                    "LLM call in an API route with no rate limit (cost abuse / denial of wallet)",
                    "Require auth, add per-user rate limits (e.g. @upstash/ratelimit) and a max_tokens cap, set provider spend limits")
    if ext in JS_EXT and re.search(r"^\s*['\"]use server['\"]", text, re.M):
        if re.search(r"export\s+(?:async\s+function|const\s+\w+\s*=\s*async)", text) and not AUTH_MARKERS.search(text):
            rep.add("server-action-missing-auth", "HIGH", rel, first_line_matching(text, re.compile(r"export\s+(?:async|const)")),
                    "Server action without an auth check (server actions are public POST endpoints)",
                    "Verify the session and authorise inside every exported action")
        if LLM_CALL.search(text) and not RATE_LIMIT_MARKERS.search(text):
            rep.add("llm-no-rate-limit", "MEDIUM", rel, first_line_matching(text, LLM_CALL),
                    "LLM call in a server action with no rate limit (cost abuse)", "Add per-user rate limits and token caps")
    # Python web handlers calling LLMs without limits
    if ext == ".py" and LLM_CALL.search(text) and re.search(r"@(?:app|router|bp)\.(?:post|get|route)", text) and not RATE_LIMIT_MARKERS.search(text):
        rep.add("llm-no-rate-limit", "MEDIUM", rel, first_line_matching(text, LLM_CALL),
                "LLM call in a web handler with no rate limit (cost abuse)", "Add slowapi/Flask-Limiter limits per user and a max_tokens cap")
    # Firebase rules
    if base.endswith(".rules") or base in {"firestore.rules", "storage.rules"}:
        for i, l in enumerate(text.splitlines(), 1):
            if re.search(r"allow\s+(?:read|write|read\s*,\s*write|write\s*,\s*read|get|list|create|update|delete)[^;]*:\s*if\s+true\s*;|allow\s+(?:read|write)(?:\s*,\s*(?:read|write))?\s*;", l):
                rep.add("firebase-open-rules", "HIGH", rel, i, "Firebase rule allows access to everyone",
                        "Require request.auth != null and match request.auth.uid to the document owner")
            elif re.search(r"request\.time\s*<\s*timestamp\.date", l):
                rep.add("firebase-open-rules", "HIGH", rel, i, "Firebase 'test mode' rule (open to everyone until a date)",
                        "Replace with owner-based rules")
    if base in {"database.rules.json"}:
        for i, l in enumerate(text.splitlines(), 1):
            if re.search(r"['\"]\.(?:read|write)['\"]\s*:\s*(?:true|['\"]true['\"])", l):
                rep.add("firebase-open-rules", "HIGH", rel, i, "Realtime Database rule open to everyone",
                        "Use \"auth != null && auth.uid === $uid\" style rules")
    # Supabase storage bucket created public
    if ext == ".sql":
        for i, l in enumerate(text.splitlines(), 1):
            if re.search(r"insert\s+into\s+storage\.buckets.*\btrue\b", l, re.I) or re.search(r"public\s*=\s*true", l, re.I) and "storage" in l.lower():
                rep.add("supabase-public-bucket", "MEDIUM", rel, i, "Public storage bucket — every object is world-readable",
                        "Make it private and serve signed URLs; keep ID documents/selfies private")


CREATE_TABLE = re.compile(r"create\s+table\s+(?:if\s+not\s+exists\s+)?(?:\"?public\"?\.)?\"?([a-zA-Z_][\w]*)\"?\s*\(", re.I)
ENABLE_RLS = re.compile(r"alter\s+table\s+(?:if\s+exists\s+)?(?:only\s+)?(?:\"?public\"?\.)?\"?([a-zA-Z_][\w]*)\"?\s+enable\s+row\s+level\s+security", re.I)
DISABLE_RLS = re.compile(r"alter\s+table\s+(?:if\s+exists\s+)?(?:\"?public\"?\.)?\"?([a-zA-Z_][\w]*)\"?\s+disable\s+row\s+level\s+security", re.I)


def scan_rls(rep: Report, sql_files: dict[str, str], uses_supabase: bool) -> None:
    if not sql_files or not uses_supabase:
        return
    created: dict[str, tuple[str, int]] = {}
    enabled: set[str] = set()
    for rel, text in sql_files.items():
        for i, l in enumerate(text.splitlines(), 1):
            if re.search(r"create\s+table\s+(?:if\s+not\s+exists\s+)?(?:auth|storage|private|extensions)\.", l, re.I):
                continue
            m = CREATE_TABLE.search(l)
            if m:
                created.setdefault(m.group(1).lower(), (rel, i))
            for m in ENABLE_RLS.finditer(l):
                enabled.add(m.group(1).lower())
            m = DISABLE_RLS.search(l)
            if m:
                rep.add("supabase-rls-disabled", "HIGH", rel, i, f"Row Level Security disabled on {m.group(1)}",
                        "Enable RLS and add owner-scoped policies")
    for table, (rel, i) in sorted(created.items()):
        if table not in enabled:
            rep.add("supabase-rls-missing", "HIGH", rel, i,
                    f"Table '{table}' is created without 'enable row level security' — the anon key can read/write it (cf. CVE-2025-48757)",
                    f"alter table public.{table} enable row level security; then add policies like using (auth.uid() = user_id)")


def git_tracked_env(root: str) -> list[str]:
    if not os.path.isdir(os.path.join(root, ".git")):
        return []
    try:
        out = subprocess.run(["git", "-C", root, "ls-files"], capture_output=True, text=True, timeout=20).stdout
    except (OSError, subprocess.SubprocessError):
        return []
    bad = []
    for f in out.splitlines():
        b = os.path.basename(f)
        if (b == ".env" or b.startswith(".env.")) and not re.search(r"\.(example|sample|template|dist|defaults)$", b):
            bad.append(f)
    return bad


def env_not_ignored(root: str) -> list[str]:
    """Without git: .env files present but no .gitignore entry covering them."""
    envs = [f for f in os.listdir(root) if (f == ".env" or f.startswith(".env.")) and not re.search(r"\.(example|sample|template)$", f)]
    if not envs:
        return []
    gi = os.path.join(root, ".gitignore")
    patterns = read_text(gi) if os.path.exists(gi) else ""
    if re.search(r"^\s*\.env(\*|\.\*|\.local|$)", patterns, re.M) or re.search(r"^\s*\*\.env", patterns, re.M):
        return []
    return envs


# ---------------------------------------------------------------- dependencies

Fetcher = Callable[[str], int]


def http_status(url: str) -> int:
    req = urllib.request.Request(url, method="GET", headers={"Accept": "application/vnd.npm.install-v1+json", "User-Agent": "tensile-audit"})
    try:
        with urllib.request.urlopen(req, timeout=15) as r:
            return r.status
    except urllib.error.HTTPError as e:
        return e.code
    except Exception:
        return 0


def npm_url(name: str) -> str:
    # scoped names keep the @ and encode the slash: @scope%2Fname
    return "https://registry.npmjs.org/" + urllib.parse.quote(name, safe="@")


def check_npm(names: Iterable[str], fetch: Fetcher = http_status) -> list[str]:
    return [n for n in names if fetch(npm_url(n)) == 404]


def check_pypi(names: Iterable[str], fetch: Fetcher = http_status) -> list[str]:
    return [n for n in names if fetch(f"https://pypi.org/pypi/{urllib.parse.quote(n)}/json") == 404]


def package_json_deps(path: str) -> dict[str, tuple[str, int]]:
    text = read_text(path)
    try:
        data = json.loads(text)
    except json.JSONDecodeError:
        return {}
    out = {}
    for key in ("dependencies", "devDependencies", "optionalDependencies", "peerDependencies"):
        for name, ver in (data.get(key) or {}).items():
            if isinstance(ver, str) and re.match(r"^(file:|link:|workspace:|git|github:|http|npm:|portal:)", ver):
                continue
            line = first_line_matching(text, re.compile(r'"' + re.escape(name) + r'"\s*:'))
            out[name] = (ver, line)
    return out


def requirements_deps(path: str) -> dict[str, int]:
    out = {}
    for i, l in enumerate(read_text(path).splitlines(), 1):
        l = l.split("#", 1)[0].strip()
        if not l or l.startswith(("-", "git+", "http")):
            continue
        m = re.match(r"^([A-Za-z0-9][A-Za-z0-9._\-]*)", l)
        if m:
            out[m.group(1)] = i
    return out


def scan_deps(rep: Report, root: str, rel_paths: list[str], online: bool, fetch: Fetcher = http_status) -> None:
    for rel in rel_paths:
        full = os.path.join(root, rel)
        base = os.path.basename(rel)
        if base == "package.json":
            deps = package_json_deps(full)
            for name, (ver, line) in deps.items():
                if ver.strip() in {"*", "latest", ""}:
                    rep.add("dep-unpinned", "LOW", rel, line, f"{name} is unpinned ({ver or 'empty'})",
                            "Pin a version range and commit the lockfile")
            if online and deps:
                for name in check_npm(deps, fetch):
                    rep.add("dep-not-on-registry", "HIGH", rel, deps[name][1],
                            f"'{name}' does not exist on npm — hallucinated or private name (slopsquatting / dependency confusion risk)",
                            "Remove it or replace with the real package; if private, pin the scope to your registry in .npmrc")
        elif base == "requirements.txt" and online:
            deps = requirements_deps(full)
            for name in check_pypi(deps, fetch):
                rep.add("dep-not-on-registry", "HIGH", rel, deps[name],
                        f"'{name}' does not exist on PyPI — hallucinated or private name (slopsquatting risk)",
                        "Remove it or replace with the real package")


# ---------------------------------------------------------------- project-level

def scan_project_level(rep: Report, root: str, texts: dict[str, str]) -> None:
    is_next = any(re.search(r"(^|/)next\.config\.(js|mjs|ts)$", r) for r in texts)
    is_express = any(re.search(r"\bexpress\(\)", t) for r, t in texts.items() if os.path.splitext(r)[1] in JS_EXT)
    all_code = "\n".join(texts.values())
    if (is_next or is_express) and "Content-Security-Policy" not in all_code and "contentSecurityPolicy" not in all_code and "helmet" not in all_code:
        target = next((r for r in texts if re.search(r"(^|/)next\.config\.", r)), None) or next(
            (r for r, t in texts.items() if re.search(r"\bexpress\(\)", t)), "")
        rep.add("missing-security-headers", "LOW", target, 1,
                "No Content-Security-Policy / security headers configured",
                "Next.js: headers() in next.config with CSP, X-Frame-Options/frame-ancestors, nosniff, Referrer-Policy, HSTS. Express: app.use(helmet())")


# ---------------------------------------------------------------- driver

def audit(root: str, online: bool = False, include_build: bool = False, fetch: Fetcher = http_status) -> Report:
    root = os.path.abspath(root)
    rep = Report(root=root)
    texts: dict[str, str] = {}
    sql_files: dict[str, str] = {}
    dep_files: list[str] = []
    for path in iter_files(root, include_build):
        rel = os.path.relpath(path, root)
        try:
            with open(path, encoding="utf-8", errors="strict") as fh:
                text = fh.read()
        except (UnicodeDecodeError, OSError):
            continue
        rep.files_scanned += 1
        texts[rel] = text
        scan_text(rep, rel, text)
        scan_file_level(rep, rel, text)
        if rel.endswith(".sql"):
            sql_files[rel] = text
        if os.path.basename(rel) in {"package.json", "requirements.txt"}:
            dep_files.append(rel)
    uses_supabase = any("supabase" in r.lower() for r in texts) or any("supabase" in t for t in texts.values())
    scan_rls(rep, sql_files, uses_supabase)
    for f in git_tracked_env(root):
        rep.add("env-file-tracked", "HIGH", f, 1, ".env file is tracked by git — its secrets are in history",
                "git rm --cached <file>; add .env* to .gitignore; rotate every secret in it")
    for f in env_not_ignored(root):
        rep.add("env-file-not-ignored", "MEDIUM", f, 1, ".env file present but not covered by .gitignore",
                "Add .env* (keep .env.example) to .gitignore")
    scan_deps(rep, root, dep_files, online, fetch)
    scan_project_level(rep, root, texts)
    # de-duplicate (same rule, file, line)
    seen, uniq = set(), []
    for f in rep.findings:
        k = (f.rule, f.file, f.line)
        if k not in seen:
            seen.add(k)
            uniq.append(f)
    uniq.sort(key=lambda f: (-SEVERITY_ORDER[f.severity], f.file, f.line))
    rep.findings = uniq
    return rep


def summary(rep: Report) -> str:
    counts = {s: sum(1 for f in rep.findings if f.severity == s) for s in SEVERITY_ORDER}
    out = [f"audit: {rep.root}", f"files scanned: {rep.files_scanned}   HIGH {counts['HIGH']}  MEDIUM {counts['MEDIUM']}  LOW {counts['LOW']}", ""]
    for f in rep.findings:
        out.append(f"[{f.severity}] {f.file}:{f.line}  {f.rule}")
        out.append(f"    {f.message}")
        out.append(f"    fix: {f.fix}")
    if not rep.findings:
        out.append("no findings (a clean scan is not proof of security — still review auth/ownership by hand)")
    return "\n".join(out)


def to_json(rep: Report) -> str:
    counts = {s: sum(1 for f in rep.findings if f.severity == s) for s in SEVERITY_ORDER}
    return json.dumps({"root": rep.root, "files_scanned": rep.files_scanned, "counts": counts,
                       "findings": [asdict(f) for f in rep.findings]}, indent=2)


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("path", help="project folder to scan")
    ap.add_argument("--json", action="store_true", help="JSON on stdout (human summary goes to stderr)")
    ap.add_argument("--online", action="store_true", help="check npm/PyPI that every dependency exists")
    ap.add_argument("--include-build", action="store_true", help="also scan build output (.next, dist, build) for leaked keys")
    ap.add_argument("--fail-on", choices=["high", "medium", "low"], default="high")
    a = ap.parse_args(argv)
    if not os.path.isdir(a.path):
        print(f"not a directory: {a.path}", file=sys.stderr)
        return 2
    rep = audit(a.path, online=a.online, include_build=a.include_build)
    if a.json:
        print(to_json(rep))
        print(summary(rep), file=sys.stderr)
    else:
        print(summary(rep))
    threshold = SEVERITY_ORDER[a.fail_on.upper()]
    return 1 if any(SEVERITY_ORDER[f.severity] >= threshold for f in rep.findings) else 0


if __name__ == "__main__":
    sys.exit(main())
