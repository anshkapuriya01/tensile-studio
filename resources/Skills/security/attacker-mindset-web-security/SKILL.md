---
name: attacker-mindset-web-security
description: "Use when securing a web app or API: think like an attacker, then fix."
category: security
version: 1.0.0
author: Tensile
license: MIT
platforms: [linux, macos, windows]
metadata:
  tensile:
    category: security
    tags: [security, owasp, pentest, appsec, vulnerabilities, injection, xss, ssrf, idor, jwt, hardening]
    related_skills: [vibe-coded-app-audit, networking-fundamentals, systematic-debugging, test-driven-development]
---

# Attacker Mindset for Web Security

Defenders who only read checklists miss what attackers actually do. This skill
uses attacker technique to find vulnerabilities **in the user's own project**,
then fixes them and proves the fix.

## The Iron Rules

```
1. SCOPE: only test code and systems the user owns or is authorised to test.
   Never scan, probe or exploit third-party hosts, APIs or infrastructure.
2. FIX, DON'T JUST REPORT: every confirmed vulnerability gets a code/config fix.
3. PROVE IT: each fix comes with a test or local proof-of-concept request that
   succeeded before the fix and fails after it.
4. REPORT: finish with a list of what was found, what was fixed, and the proof.
```

Why: a finding without a fix leaves the user exposed; a fix without proof is a
guess. Testing systems you are not authorised to test is illegal in most
jurisdictions (e.g. the US CFAA, the UK Computer Misuse Act) regardless of intent.

Run proofs-of-concept against `localhost`, a local container, or a staging
environment the user confirms they control. If the only target is production,
stop and ask. Never use real user data in a PoC; never exfiltrate secrets you
find — note the file:line, rotate, and move on.

## When to Use

- "Audit / pentest / harden / secure my app or API"
- Reviewing a PR that touches auth, sessions, file handling, queries, URLs fetched
  server-side, payments, webhooks, or user-supplied HTML
- After a security incident, to find siblings of the bug
- For AI-generated codebases, also load `vibe-coded-app-audit` (it has a scanner)

## The Procedure

### Phase 1 — Threat model (10 minutes, write it down)

Answer in a scratch file:
1. **Assets**: what would hurt if stolen/changed? (PII, money, credentials, admin actions, LLM spend)
2. **Actors**: anonymous visitor, logged-in user, other tenant, admin, internal service, compromised dependency.
3. **Trust boundaries**: browser→server, server→DB, server→third-party, webhook→server, CI→registry.
4. **Worst cases**: "user A reads user B's invoices", "anyone triggers refunds", "attacker runs code on the box".

Use STRIDE (Spoofing, Tampering, Repudiation, Information disclosure, Denial of
service, Elevation of privilege) as a prompt per boundary.

### Phase 2 — Map the attack surface like recon

Attackers enumerate before they exploit. Do the same from the source:

```bash
# Every HTTP entry point
rg -n "app\.(get|post|put|patch|delete|all)\(|router\.(get|post|put|patch|delete)\(" --type js --type ts
rg -n "export (async )?function (GET|POST|PUT|PATCH|DELETE)" -g 'app/**/route.*'     # Next.js route handlers
rg -n "^\s*['\"]use server['\"]" -g '*.{ts,tsx,js,jsx}'                                  # Next.js server actions
rg -n "@(app|router)\.(get|post|put|patch|delete)\(|@api_view|path\(|re_path\(" --type py
# Dangerous sinks
rg -n "exec\(|execSync|spawn\(|child_process|subprocess|os\.system|eval\(|new Function|pickle\.loads|yaml\.load\(" 
rg -n "innerHTML|dangerouslySetInnerHTML|v-html|\|safe|mark_safe|render_template_string"
rg -n "fetch\(|axios|requests\.(get|post)|urllib|httpx" # server-side fetches → SSRF candidates
rg -n "readFile|sendFile|open\(|send_file|path\.join" # path traversal candidates
# Config and secrets
rg -n "cors\(|Access-Control-Allow-Origin|helmet|csp|SameSite|httpOnly|DEBUG|NODE_ENV"
git ls-files | rg -n "\.env($|\.)|\.pem$|id_rsa|credentials"
```

Produce a table: route/action → auth required? → role/ownership check? →
inputs → sinks reached. Every row without an explicit authorization decision is
a candidate. Also list: third-party callbacks (webhooks), file uploads, server-side
URL fetches, background jobs consuming user data, admin panels, GraphQL schemas,
and public storage buckets.

### Phase 3 — Check each vulnerability class

Walk the classes in `references/` against the map. For each class: how an
attacker tests it, vulnerable vs fixed code (JS/TS + Python), and how to verify.

| Reference | Classes |
|---|---|
| `references/attack-lifecycle.md` | Recon → surface mapping → enumeration → exploitation → privesc → persistence → exfiltration; MITRE ATT&CK tactics |
| `references/owasp-top10.md` | OWASP Top 10 2021 and 2025, API Security Top 10 2023, LLM Top 10 2025 mapping |
| `references/injection.md` | SQL, NoSQL, OS command, LDAP, SSTI, XXE, insecure deserialization |
| `references/client-side.md` | XSS (reflected/stored/DOM), CSRF, clickjacking, CORS misconfig, open redirect, prototype pollution |
| `references/auth-access.md` | IDOR/BOLA, broken function-level auth, mass assignment, broken auth, JWT flaws, session fixation, brute force / credential stuffing / rate limiting |
| `references/server-side.md` | SSRF (incl. 169.254.169.254), path traversal, file upload abuse, ReDoS, race conditions/TOCTOU, business logic, DoS |
| `references/supply-chain.md` | Typosquatting, slopsquatting, dependency confusion, malicious install scripts, subdomain takeover |

Prioritise by impact × reachability: unauthenticated → authenticated →
admin-only. Broken access control is #1 in both OWASP 2021 and 2025 — check
ownership on every object fetch before anything exotic.

Quick header check against the user's local server:
`python3 scripts/check_headers.py http://localhost:3000/` (refuses non-local hosts
unless `--i-own-this-host` is passed).

### Phase 4 — Fix

- Fix at the root (parameterise the query, enforce ownership in the data layer),
  not with a blocklist on one input. Blocklists get bypassed.
- Prefer the framework's built-in control (ORM params, auto-escaping, CSRF
  middleware, `helmet`, Django security middleware) over hand-rolled code.
- Fix siblings: grep for the same pattern everywhere, not just the reported spot.
- Secrets that were ever committed or shipped to a browser are burned: remove
  them **and tell the user to rotate them** — removal from git history alone does
  not un-leak them.

### Phase 5 — Prove

For every fix, write a regression test that encodes the attack:

```ts
// IDOR proof (Jest + supertest): user B must not read user A's invoice
it("denies cross-tenant invoice read", async () => {
  const res = await request(app).get(`/api/invoices/${invoiceOfA}`).set("Authorization", `Bearer ${tokenOfB}`);
  expect(res.status).toBe(404); // was 200 before the fix
});
```

```python
# SQLi proof (pytest): the classic payload must not widen the result set
def test_search_is_parameterised(client):
    r = client.get("/search", params={"q": "' OR '1'='1"})
    assert r.status_code == 200 and r.json() == []   # returned every row before the fix
```

Or a local PoC: `curl -i 'http://localhost:3000/api/files?name=../../etc/passwd'`
→ show the before (200 + file contents) and after (400/404). Run the test
**before** the fix to see it fail (red), then after (green). A test that never
failed proves nothing.

### Phase 6 — Report

End with:

```
## Security fixes
| # | Class | Location | Impact | Fix | Proof |
|---|-------|----------|--------|-----|-------|
| 1 | IDOR (A01) | app/api/invoices/[id]/route.ts:12 | any user reads any invoice | ownership check in getInvoice() | tests/invoices.test.ts "denies cross-tenant…" red→green |
## Needs the user
- Rotate STRIPE key (was in client bundle since <commit>)
## Not fixed / out of scope (with reason)
```

## Common Pitfalls

- **Trusting the client.** Hidden fields, disabled buttons, client-side role checks
  and frontend route guards are UX, not security. Re-check on the server.
- **Auth ≠ authorization.** "Logged in" doesn't mean "allowed to touch this object".
- **Middleware-only auth.** Edge middleware can be bypassed (e.g. Next.js
  CVE-2025-29927 via the `x-middleware-subrequest` header); check in the handler / data layer too.
- **Fixing the PoC string, not the bug.** Escaping `<script>` but not `onerror=` is not a fix.
- **Skipping the red step.** Write the failing test first; otherwise you can't tell a fix from a no-op.
- **Testing someone else's system** because "it's public". Public ≠ authorised.
