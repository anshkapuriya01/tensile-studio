#!/usr/bin/env python3
"""Smoke-check a local web page with Playwright (Python, sync API).

Loads a localhost URL in headless Chromium, records console errors, page
errors and failed requests, optionally asserts that text or an ARIA role is
visible, saves a full-page screenshot, and prints a short report.

Requires: pip install playwright && python -m playwright install chromium
Only localhost / 127.0.0.1 URLs (or file://) are allowed.

Examples:
  check_page.py http://localhost:5173
  check_page.py http://localhost:5173/login --expect-text "Sign in" \
      --expect-role "button:Sign in" --screenshot shots/login.png
  with_server.py --server "npm run dev" --port 5173 -- \
      python check_page.py http://localhost:5173 --expect-text "Dashboard"

Exit code 0 when every check passed, 1 when a check failed, 2 on usage or
setup errors.
"""
import argparse
import sys
from urllib.parse import urlparse

LOCAL_HOSTS = {"localhost", "127.0.0.1", "::1", "[::1]"}


def parse_args():
    p = argparse.ArgumentParser(
        description="Headless Playwright smoke check for a local web page.")
    p.add_argument("url", help="http://localhost:PORT/path or file:///path.html")
    p.add_argument("--expect-text", action="append", default=[],
                   help="text that must be visible (repeatable)")
    p.add_argument("--expect-role", action="append", default=[],
                   help="ROLE or ROLE:NAME that must be visible, e.g. "
                        "'heading:Welcome' or 'button:Save' (repeatable)")
    p.add_argument("--screenshot", default=None,
                   help="path for a full-page PNG screenshot")
    p.add_argument("--timeout", type=float, default=10.0,
                   help="seconds to wait for each expectation (default 10)")
    p.add_argument("--allow-console-errors", action="store_true",
                   help="do not fail on console.error / uncaught page errors")
    p.add_argument("--viewport", default="1280x800",
                   help="viewport WIDTHxHEIGHT (default 1280x800)")
    p.add_argument("--headed", action="store_true",
                   help="show the browser window (debugging only)")
    return p.parse_args()


def main():
    args = parse_args()
    parsed = urlparse(args.url)
    if parsed.scheme not in ("http", "https", "file"):
        print("url must be http(s):// or file://", file=sys.stderr)
        return 2
    if parsed.scheme != "file" and parsed.hostname not in LOCAL_HOSTS:
        print("only localhost URLs are allowed", file=sys.stderr)
        return 2
    try:
        width, height = (int(v) for v in args.viewport.lower().split("x"))
    except ValueError:
        print("--viewport must look like 1280x800", file=sys.stderr)
        return 2

    try:
        from playwright.sync_api import sync_playwright, expect
    except ImportError:
        print("playwright is not installed: pip install playwright && "
              "python -m playwright install chromium", file=sys.stderr)
        return 2

    failures = []
    console_errors, page_errors, failed_requests = [], [], []
    timeout_ms = int(args.timeout * 1000)

    with sync_playwright() as pw:
        browser = pw.chromium.launch(headless=not args.headed)
        page = browser.new_page(viewport={"width": width, "height": height})
        page.on("console", lambda m: console_errors.append(m.text)
                if m.type == "error" else None)
        page.on("pageerror", lambda e: page_errors.append(str(e)))
        page.on("requestfailed", lambda r: failed_requests.append(
            f"{r.method} {r.url} ({r.failure})"))

        response = page.goto(args.url, wait_until="domcontentloaded")
        if response is not None and response.status >= 400:
            failures.append(f"HTTP {response.status} for {args.url}")
        try:
            page.wait_for_load_state("networkidle", timeout=timeout_ms)
        except Exception:
            # Apps with long-polling or websockets never go idle; that is fine,
            # the expectations below wait on real conditions.
            pass

        for text in args.expect_text:
            try:
                expect(page.get_by_text(text).first).to_be_visible(timeout=timeout_ms)
                print(f"PASS text visible: {text!r}")
            except AssertionError:
                failures.append(f"text not visible: {text!r}")

        for spec in args.expect_role:
            role, _, name = spec.partition(":")
            loc = page.get_by_role(role, name=name) if name else page.get_by_role(role)
            try:
                expect(loc.first).to_be_visible(timeout=timeout_ms)
                print(f"PASS role visible: {spec!r}")
            except AssertionError:
                failures.append(f"role not visible: {spec!r}")

        if args.screenshot:
            page.screenshot(path=args.screenshot, full_page=True)
            print(f"screenshot: {args.screenshot}")

        print(f"title: {page.title()!r}")
        browser.close()

    for label, items in (("console error", console_errors),
                         ("page error", page_errors),
                         ("failed request", failed_requests)):
        for item in items:
            print(f"{label}: {item}")
    if not args.allow_console_errors and (console_errors or page_errors):
        failures.append(f"{len(console_errors)} console error(s), "
                        f"{len(page_errors)} page error(s)")

    for f in failures:
        print(f"FAIL {f}")
    print("RESULT:", "FAIL" if failures else "PASS")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
