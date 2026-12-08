#!/usr/bin/env python3
"""Tests for audit.py. Run: python3 test_audit.py

Secrets are assembled at runtime (never stored whole in the fixtures) so the
fixture files can't trip secret scanners / push protection.
"""
import base64
import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
import unittest
from contextlib import redirect_stdout, redirect_stderr

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import audit  # noqa: E402

VULN = os.path.join(HERE, "fixtures", "vulnerable")
CLEAN = os.path.join(HERE, "fixtures", "clean")


def rules(rep, severity=None):
    return {f.rule for f in rep.findings if severity is None or f.severity == severity}


def fake_jwt(role: str) -> str:
    enc = lambda d: base64.urlsafe_b64encode(json.dumps(d).encode()).decode().rstrip("=")
    return enc({"alg": "HS256", "typ": "JWT"}) + "." + enc({"iss": "supabase", "role": role, "ref": "abcdefgh"}) + ".c2lnbmF0dXJlLWZvci10ZXN0cw"


class VulnerableFixtureTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.rep = audit.audit(VULN)

    def test_expected_rules_fire(self):
        expected = {
            "server-action-missing-auth", "route-missing-auth", "webhook-unverified", "debug-enabled",
            "sql-string-built", "ssti-render-template-string", "tls-verify-disabled", "insecure-deserialization",
            "client-env-secret", "eval", "firebase-open-rules", "command-injection", "supabase-rls-missing",
            "llm-no-rate-limit", "prompt-injection-system", "verbose-errors", "xss-dangerously-set-inner-html",
            "xss-inner-html", "cors-wildcard", "open-redirect", "missing-security-headers", "dep-unpinned",
            "mass-assignment",
        }
        missing = expected - rules(self.rep)
        self.assertFalse(missing, f"rules that did not fire: {missing}")

    def test_findings_have_location_severity_and_fix(self):
        for f in self.rep.findings:
            self.assertIn(f.severity, audit.SEVERITY_ORDER)
            self.assertTrue(f.file and f.line >= 1 and f.fix, f)

    def test_rls_only_flags_table_without_rls(self):
        rls = [f for f in self.rep.findings if f.rule == "supabase-rls-missing"]
        self.assertEqual(len(rls), 1)
        self.assertIn("profiles", rls[0].message)

    def test_vite_and_next_public_secret_prefixes(self):
        msgs = " ".join(f.message for f in self.rep.findings if f.rule == "client-env-secret")
        self.assertIn("VITE_OPENAI_API_KEY", msgs)
        self.assertIn("NEXT_PUBLIC_SUPABASE_SERVICE_ROLE_KEY", msgs)

    def test_cli_exit_code_1_on_high(self):
        with redirect_stdout(io.StringIO()):
            self.assertEqual(audit.main([VULN]), 1)

    def test_json_output_parses(self):
        out, err = io.StringIO(), io.StringIO()
        with redirect_stdout(out), redirect_stderr(err):
            audit.main([VULN, "--json"])
        data = json.loads(out.getvalue())
        self.assertGreater(data["counts"]["HIGH"], 0)
        self.assertIn("file", data["findings"][0])
        self.assertIn("files scanned", err.getvalue(), "human summary goes to stderr")


class CleanFixtureTests(unittest.TestCase):
    def test_clean_project_has_no_findings(self):
        rep = audit.audit(CLEAN)
        self.assertEqual([(f.rule, f.file, f.line) for f in rep.findings], [])

    def test_cli_exit_code_0(self):
        with redirect_stdout(io.StringIO()):
            self.assertEqual(audit.main([CLEAN, "--fail-on", "low"]), 0)


class RuntimeSecretTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.mkdtemp(prefix="audit-test-")

    def tearDown(self):
        shutil.rmtree(self.tmp, ignore_errors=True)

    def write(self, rel, text):
        p = os.path.join(self.tmp, rel)
        os.makedirs(os.path.dirname(p), exist_ok=True)
        with open(p, "w") as fh:
            fh.write(text)

    def test_secret_formats_detected_and_redacted(self):
        stripe = "sk_" + "live_" + "4eC39HqLyjWDarjtT1zdp7dcAB"
        aws = "AKIA" + "Z" * 16
        gh = "ghp_" + "a1B2" * 9
        openai = "sk-" + "proj-" + "Q" * 40
        anthropic = "sk-" + "ant-api03-" + "x" * 40
        pk = "-----BEGIN " + "RSA PRIVATE KEY-----"
        self.write("server/config.ts", "\n".join([
            f'export const stripeKey = "{stripe}";',
            f'const aws = "{aws}";',
            f'const gh = "{gh}";',
            f'const oai = "{openai}";',
            f'const ant = "{anthropic}";',
            f'const key = `{pk}`;',
            'const db = "postgres://admin:Sup3rS3cretPw@db.internal:5432/app";',  # audit: ignore (test fixture)
            'const adminPassword = "hunter2hunter2";',  # audit: ignore (test fixture)
            'const placeholder = "your-api-key-here";  // should not fire',
        ]))
        rep = audit.audit(self.tmp)
        found = rules(rep)
        for r in ("secret-stripe-live", "secret-aws-access-key", "secret-github", "secret-openai",
                  "secret-anthropic", "secret-private-key", "secret-database-url", "secret-generic"):
            self.assertIn(r, found)
        generic = [f for f in rep.findings if f.rule == "secret-generic"]
        self.assertEqual(len(generic), 1, generic)
        printed = audit.summary(rep) + audit.to_json(rep)
        for secret in (stripe, aws, gh, openai, anthropic):
            self.assertNotIn(secret, printed, "full secrets must never be printed")

    def test_service_role_jwt_detected_anon_ignored(self):
        self.write("components/Client.tsx", f'"use client";\nconst k = "{fake_jwt("service_role")}";\nconst a = "{fake_jwt("anon")}";\n')
        rep = audit.audit(self.tmp)
        hits = [f for f in rep.findings if f.rule == "supabase-service-role-key"]
        self.assertEqual(len(hits), 1)
        self.assertEqual(hits[0].line, 2)
        self.assertIn("client-side", hits[0].message)

    def test_service_role_reference_in_client_code(self):
        self.write("components/Admin.tsx", '"use client";\nconst key = process.env.SUPABASE_SERVICE_ROLE_KEY;\n')
        self.write("app/api/admin/route.ts", 'import { auth } from "@/auth";\nconst key = process.env.SUPABASE_SERVICE_ROLE_KEY;\nexport async function GET() { await auth(); }\n')
        rep = audit.audit(self.tmp)
        hits = [f for f in rep.findings if f.rule == "supabase-service-role-client"]
        self.assertEqual([h.file for h in hits], [os.path.join("components", "Admin.tsx")])

    def test_inner_html_constants_and_literals_not_flagged(self):
        self.write("ui.js", "btn.innerHTML = ICON_SVG;\nel.innerHTML = '';\nel.innerHTML = userBio;\n")
        hits = [f.line for f in audit.audit(self.tmp).findings if f.rule == "xss-inner-html"]
        self.assertEqual(hits, [3])

    def test_suppression_comment(self):
        self.write("a.js", "el.innerHTML = html; // audit: ignore (sanitised upstream)\n")
        self.assertEqual(audit.audit(self.tmp).findings, [])

    def test_env_tracked_by_git(self):
        if not shutil.which("git"):
            self.skipTest("git not installed")
        self.write(".env", "OPENAI_API_KEY=placeholder\n")
        self.write(".env.example", "OPENAI_API_KEY=\n")
        run = lambda *a: subprocess.run(["git", "-C", self.tmp, *a], capture_output=True, check=True)
        run("init", "-q")
        run("add", "-f", ".env", ".env.example")
        rep = audit.audit(self.tmp)
        tracked = [f.file for f in rep.findings if f.rule == "env-file-tracked"]
        self.assertEqual(tracked, [".env"])

    def test_env_not_ignored_without_git(self):
        self.write(".env.local", "X=1\n")
        self.assertIn("env-file-not-ignored", rules(audit.audit(self.tmp)))
        self.write(".gitignore", ".env*\n")
        self.assertNotIn("env-file-not-ignored", rules(audit.audit(self.tmp)))

    def test_build_output_skipped_unless_requested(self):
        self.write(".next/static/chunks/main.js", 'const k="' + "sk_" + "live_" + "Z" * 24 + '";')
        self.assertNotIn("secret-stripe-live", rules(audit.audit(self.tmp)))
        self.assertIn("secret-stripe-live", rules(audit.audit(self.tmp, include_build=True)))


class OnlineDependencyTests(unittest.TestCase):
    """--online logic with a fake registry (no network needed)."""

    def fake_fetch(self, url):
        known = {"next", "react", "@supabase/supabase-js", "openai", "stripe", "lodash", "flask", "requests"}
        for name in known:
            if url.endswith("/" + name) or url.endswith("/" + name.replace("/", "%2F")) or f"/pypi/{name}/json" in url:
                return 200
        return 404

    def test_hallucinated_packages_flagged(self):
        rep = audit.audit(VULN, online=True, fetch=self.fake_fetch)
        msgs = [f.message for f in rep.findings if f.rule == "dep-not-on-registry"]
        self.assertTrue(any("react-supabase-auth-magic-helper" in m for m in msgs), msgs)
        self.assertTrue(any("flask-gpt-autoschema" in m for m in msgs), msgs)
        self.assertFalse(any("'next'" in m or "'react'" in m for m in msgs), msgs)

    def test_scoped_name_url_encoding(self):
        self.assertEqual(audit.npm_url("@supabase/supabase-js"), "https://registry.npmjs.org/@supabase%2Fsupabase-js")


class HeuristicUnitTests(unittest.TestCase):
    def test_client_file_detection(self):
        self.assertTrue(audit.is_client_file("components/Button.tsx", ""))
        self.assertTrue(audit.is_client_file("lib/x.ts", "'use client'\n"))
        self.assertFalse(audit.is_client_file("app/api/x/route.ts", ""))
        self.assertFalse(audit.is_client_file("app/actions.ts", "'use server'\n"))
        self.assertFalse(audit.is_client_file("backend/app.py", ""))

    def test_jwt_role(self):
        self.assertEqual(audit.jwt_role(fake_jwt("service_role")), "service_role")
        self.assertIsNone(audit.jwt_role("not.a.jwt"))


if __name__ == "__main__":
    unittest.main(verbosity=2)
