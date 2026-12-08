#!/usr/bin/env python3
"""Smoke-test any stdio MCP server using only the Python standard library.

Usage:
  python3 mcp_stdio_smoke.py -- node dist/index.js
  python3 mcp_stdio_smoke.py --call billing_list_invoices --args '{"customer_id":"cus_123"}' -- python3 server.py

Performs initialize -> notifications/initialized -> tools/list (and optionally
tools/call), prints what the server returned, and exits non-zero if the server
writes anything to stdout that is not a JSON-RPC message, returns an error, or
does not answer within the timeout. Environment variables are passed through,
so set API keys in the shell, never on the command line.
"""
from __future__ import annotations

import argparse
import json
import queue
import subprocess
import sys
import threading
import time

PROTOCOL_VERSION = "2025-06-18"


def reader(stream, out: "queue.Queue[str | None]") -> None:
    for line in iter(stream.readline, ""):
        out.put(line)
    out.put(None)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--timeout", type=float, default=20.0, help="seconds to wait per response")
    ap.add_argument("--call", help="tool name to call after tools/list")
    ap.add_argument("--args", default="{}", help="JSON object of tool arguments")
    ap.add_argument("command", nargs=argparse.REMAINDER, help="-- <server command and args>")
    ns = ap.parse_args()
    cmd = ns.command[1:] if ns.command[:1] == ["--"] else ns.command
    if not cmd:
        ap.error("missing server command after --")

    proc = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=sys.stderr,
                            text=True, bufsize=1)
    assert proc.stdin is not None and proc.stdout is not None
    stdin = proc.stdin
    lines: "queue.Queue[str | None]" = queue.Queue()
    threading.Thread(target=reader, args=(proc.stdout, lines), daemon=True).start()
    failures: list[str] = []
    next_id = 0

    def send(method: str, params: dict | None = None, notify: bool = False) -> int | None:
        nonlocal next_id
        msg: dict = {"jsonrpc": "2.0", "method": method}
        if params is not None:
            msg["params"] = params
        rid = None
        if not notify:
            next_id += 1
            rid = msg["id"] = next_id
        stdin.write(json.dumps(msg) + "\n")
        stdin.flush()
        return rid

    def wait_for(rid: int | None) -> dict | None:
        deadline = time.monotonic() + ns.timeout
        while time.monotonic() < deadline:
            try:
                line = lines.get(timeout=max(0.05, deadline - time.monotonic()))
            except queue.Empty:
                break
            if line is None:
                failures.append("server closed stdout (crashed or exited)")
                return None
            line = line.strip()
            if not line:
                continue
            try:
                msg = json.loads(line)
            except json.JSONDecodeError:
                failures.append(f"non-JSON on stdout (log to stderr instead): {line[:200]!r}")
                continue
            if msg.get("id") == rid and ("result" in msg or "error" in msg):
                if "error" in msg:
                    failures.append(f"request {rid} error: {msg['error']}")
                return msg
            # server-initiated requests/notifications are ignored
        failures.append(f"no response to request {rid} within {ns.timeout}s")
        return None

    try:
        rid = send("initialize", {"protocolVersion": PROTOCOL_VERSION, "capabilities": {},
                                  "clientInfo": {"name": "tensile-smoke", "version": "1.0.0"}})
        init = wait_for(rid)
        if init and "result" in init:
            info = init["result"].get("serverInfo", {})
            print(f"initialize: ok  server={info.get('name')} {info.get('version')} "
                  f"protocol={init['result'].get('protocolVersion')}")
            send("notifications/initialized", notify=True)
            listed = wait_for(send("tools/list", {}))
            tools = (listed or {}).get("result", {}).get("tools", [])
            print(f"tools/list: {len(tools)} tool(s)")
            for t in tools:
                desc = (t.get("description") or "").strip().splitlines()
                print(f"  - {t.get('name')}: {desc[0][:100] if desc else '(NO DESCRIPTION)'}")
                if not desc:
                    failures.append(f"tool {t.get('name')} has no description")
                if "inputSchema" not in t:
                    failures.append(f"tool {t.get('name')} has no inputSchema")
            if ns.call:
                called = wait_for(send("tools/call", {"name": ns.call, "arguments": json.loads(ns.args)}))
                if called and "result" in called:
                    res = called["result"]
                    print(f"tools/call {ns.call}: isError={res.get('isError', False)}")
                    for block in res.get("content", [])[:3]:
                        if block.get("type") == "text":
                            print("  " + block["text"][:800].replace("\n", "\n  "))
    finally:
        try:
            stdin.close()
        except Exception:
            pass
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()

    if failures:
        print("\nFAILED:")
        for f in failures:
            print(f"  - {f}")
        return 1
    print("\nOK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
