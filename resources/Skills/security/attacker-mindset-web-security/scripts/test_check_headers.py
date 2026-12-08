#!/usr/bin/env python3
"""Tests for check_headers.py. Run: python3 test_check_headers.py"""
import http.server
import io
import os
import sys
import threading
import unittest
from contextlib import redirect_stdout, redirect_stderr

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import check_headers as ch  # noqa: E402


def sev(findings, header):
    return [f["severity"] for f in findings if f["header"].lower() == header.lower()]


class AnalyseTests(unittest.TestCase):
    def test_bare_response_flags_missing_headers(self):
        f = ch.analyse("http://localhost/", 200, [("Content-Type", "text/html"), ("X-Powered-By", "Express")])
        names = {x["header"] for x in f}
        for h in ("Content-Security-Policy", "X-Frame-Options", "X-Content-Type-Options", "Referrer-Policy", "X-Powered-By"):
            self.assertIn(h, names)
        self.assertNotIn("Strict-Transport-Security", names, "HSTS only matters on https")

    def test_hardened_response_is_clean(self):
        hdrs = [("Content-Security-Policy", "default-src 'self'; frame-ancestors 'none'"),
                ("X-Content-Type-Options", "nosniff"), ("Referrer-Policy", "no-referrer"),
                ("Strict-Transport-Security", "max-age=31536000"),
                ("Set-Cookie", "session=abc; HttpOnly; Secure; SameSite=Lax; Path=/")]
        self.assertEqual(ch.analyse("https://localhost/", 200, hdrs), [])

    def test_reflected_origin_with_credentials_is_high(self):
        f = ch.analyse("http://localhost/", 200, [("Access-Control-Allow-Origin", ch.PROBE_ORIGIN),
                                                   ("Access-Control-Allow-Credentials", "true")])
        self.assertIn("HIGH", sev(f, "Access-Control-Allow-Origin"))

    def test_wildcard_without_credentials_is_low(self):
        f = ch.analyse("http://localhost/", 200, [("Access-Control-Allow-Origin", "*")])
        self.assertEqual(sev(f, "Access-Control-Allow-Origin"), ["LOW"])

    def test_session_cookie_without_httponly_is_high(self):
        f = ch.analyse("https://localhost/", 200, [("Set-Cookie", "sessionid=x; Path=/")])
        self.assertIn("HIGH", sev(f, "Set-Cookie"))

    def test_unsafe_inline_csp(self):
        f = ch.analyse("http://localhost/", 200, [("Content-Security-Policy", "script-src 'self' 'unsafe-inline'")])
        self.assertIn("MEDIUM", sev(f, "Content-Security-Policy"))


class ScopeTests(unittest.TestCase):
    def test_local_detection(self):
        for h in ("localhost", "127.0.0.1", "::1", "10.0.0.5", "192.168.1.2", "app.localhost"):
            self.assertTrue(ch.is_local_host(h), h)
        self.assertFalse(ch.is_local_host("8.8.8.8"))

    def test_refuses_public_host_without_confirmation(self):
        err = io.StringIO()
        with redirect_stderr(err):
            rc = ch.main(["http://8.8.8.8/"])
        self.assertEqual(rc, 2)
        self.assertIn("refusing", err.getvalue())


class _Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        self.send_response(200)
        self.send_header("Access-Control-Allow-Origin", self.headers.get("Origin", ""))
        self.send_header("Access-Control-Allow-Credentials", "true")
        self.send_header("Set-Cookie", "session=1; Path=/")
        self.end_headers()
        self.wfile.write(b"ok")

    def log_message(self, *a):
        pass


class LiveLocalServerTest(unittest.TestCase):
    def test_against_local_vulnerable_server(self):
        srv = http.server.HTTPServer(("127.0.0.1", 0), _Handler)
        t = threading.Thread(target=srv.serve_forever, daemon=True)
        t.start()
        try:
            out = io.StringIO()
            with redirect_stdout(out):
                rc = ch.main([f"http://127.0.0.1:{srv.server_port}/"])
            self.assertEqual(rc, 1, out.getvalue())
            self.assertIn("reflects arbitrary Origin", out.getvalue())
        finally:
            srv.shutdown()
            srv.server_close()


if __name__ == "__main__":
    unittest.main(verbosity=2)
