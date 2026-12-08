#!/usr/bin/env python3
"""Check security headers and cookie flags on a URL the user owns.

Stdlib only. Refuses non-local hosts unless --i-own-this-host is passed,
because probing systems you are not authorised to test is off-limits.

Usage:
  python3 check_headers.py http://localhost:3000/
  python3 check_headers.py https://staging.myapp.com/ --i-own-this-host --json
Exit code 1 if any HIGH finding.
"""
from __future__ import annotations

import argparse
import ipaddress
import json
import socket
import sys
import urllib.error
import urllib.parse
import urllib.request

LOCAL_NAMES = {"localhost", "localhost.localdomain"}
PROBE_ORIGIN = "https://evil.example"  # sent as Origin to detect reflected CORS


def is_local_host(host: str) -> bool:
    if not host:
        return False
    if host in LOCAL_NAMES or host.endswith(".localhost") or host.endswith(".local"):
        return True
    try:
        ip = ipaddress.ip_address(host)
        return ip.is_loopback or ip.is_private or ip.is_link_local
    except ValueError:
        pass
    try:
        infos = socket.getaddrinfo(host, None)
    except OSError:
        return False
    return all(ipaddress.ip_address(i[4][0]).is_loopback for i in infos)


def analyse(url: str, status: int, headers: list[tuple[str, str]]) -> list[dict]:
    """Pure function: findings from a response's headers (testable offline)."""
    h = {}
    for k, v in headers:
        h.setdefault(k.lower(), []).append(v)
    get = lambda k: (h.get(k) or [""])[0]
    https = url.lower().startswith("https://")
    out: list[dict] = []

    def add(sev, header, msg, fix):
        out.append({"severity": sev, "header": header, "message": msg, "fix": fix})

    csp = get("content-security-policy")
    if not csp:
        add("MEDIUM", "Content-Security-Policy", "missing CSP (XSS defence in depth)",
            "Set default-src 'self'; script-src 'self' 'nonce-…'; object-src 'none'; base-uri 'none'; frame-ancestors 'none'")
    else:
        if "'unsafe-inline'" in csp and "script-src" in csp and "nonce-" not in csp and "strict-dynamic" not in csp:
            add("MEDIUM", "Content-Security-Policy", "script-src allows 'unsafe-inline'", "Use nonces or hashes instead")
        if "'unsafe-eval'" in csp:
            add("LOW", "Content-Security-Policy", "CSP allows 'unsafe-eval'", "Remove eval usage and 'unsafe-eval'")
    if not get("x-frame-options") and "frame-ancestors" not in csp:
        add("MEDIUM", "X-Frame-Options", "page can be framed (clickjacking)",
            "X-Frame-Options: DENY or CSP frame-ancestors 'none'")
    if get("x-content-type-options").lower() != "nosniff":
        add("LOW", "X-Content-Type-Options", "missing nosniff", "X-Content-Type-Options: nosniff")
    if https and not get("strict-transport-security"):
        add("MEDIUM", "Strict-Transport-Security", "no HSTS on HTTPS response",
            "Strict-Transport-Security: max-age=31536000; includeSubDomains")
    if not get("referrer-policy"):
        add("LOW", "Referrer-Policy", "missing Referrer-Policy", "Referrer-Policy: strict-origin-when-cross-origin")
    powered = get("x-powered-by")
    if powered:
        add("LOW", "X-Powered-By", f"technology disclosure: {powered}", "Remove the header")
    server = get("server")
    if server and any(c.isdigit() for c in server):
        add("LOW", "Server", f"version disclosure: {server}", "Drop the version from the Server header")
    acao = get("access-control-allow-origin")
    acac = get("access-control-allow-credentials").lower()
    if acao == "*" and acac == "true":
        add("HIGH", "Access-Control-Allow-Origin", "wildcard origin with credentials", "Use an explicit origin allow-list")
    elif acao in (PROBE_ORIGIN, "null"):
        add("HIGH", "Access-Control-Allow-Origin", "server reflects arbitrary Origin" +
            (" with credentials" if acac == "true" else ""), "Check Origin against an allow-list")
    elif acao == "*":
        add("LOW", "Access-Control-Allow-Origin", "wildcard CORS (fine only for public, unauthenticated data)",
            "Restrict to known origins if responses are user-specific")
    for cookie in h.get("set-cookie", []):
        name = cookie.split("=", 1)[0].strip()
        low = cookie.lower()
        flags = [p.strip() for p in low.split(";")[1:]]
        sensitive = any(s in name.lower() for s in ("session", "sid", "token", "auth", "jwt"))
        if "httponly" not in flags and sensitive:
            add("HIGH", "Set-Cookie", f"cookie {name} lacks HttpOnly", "Add HttpOnly")
        if https and "secure" not in flags:
            add("MEDIUM" if sensitive else "LOW", "Set-Cookie", f"cookie {name} lacks Secure", "Add Secure")
        if not any(f.startswith("samesite") for f in flags):
            add("LOW", "Set-Cookie", f"cookie {name} has no SameSite", "Add SameSite=Lax (or Strict)")
        if "samesite=none" in flags and "secure" not in flags:
            add("MEDIUM", "Set-Cookie", f"cookie {name} SameSite=None without Secure", "Add Secure")
    return out


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *a, **k):
        return None


def fetch(url: str, timeout: float = 10.0) -> tuple[int, list[tuple[str, str]]]:
    req = urllib.request.Request(url, headers={"Origin": PROBE_ORIGIN, "User-Agent": "tensile-check-headers"})
    opener = urllib.request.build_opener(_NoRedirect)
    try:
        with opener.open(req, timeout=timeout) as r:
            return r.status, list(r.headers.items())
    except urllib.error.HTTPError as e:
        return e.code, list(e.headers.items())


def main(argv: list[str] | None = None) -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("url")
    ap.add_argument("--i-own-this-host", action="store_true", help="confirm you own / are authorised to test a non-local host")
    ap.add_argument("--json", action="store_true")
    a = ap.parse_args(argv)
    host = urllib.parse.urlsplit(a.url).hostname or ""
    if not is_local_host(host) and not a.i_own_this_host:
        print(f"refusing: {host} is not local. Only test hosts you own; pass --i-own-this-host to confirm.", file=sys.stderr)
        return 2
    status, headers = fetch(a.url)
    findings = analyse(a.url, status, headers)
    if a.json:
        print(json.dumps({"url": a.url, "status": status, "findings": findings}, indent=2))
    else:
        print(f"{a.url} -> HTTP {status}")
        for f in findings:
            print(f"  [{f['severity']}] {f['header']}: {f['message']}  fix: {f['fix']}")
        if not findings:
            print("  no header findings")
    return 1 if any(f["severity"] == "HIGH" for f in findings) else 0


if __name__ == "__main__":
    sys.exit(main())
