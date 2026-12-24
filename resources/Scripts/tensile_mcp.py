#!/usr/bin/env python3
"""Tools of the connectors (MCP servers) the user added to Tensile Studio, for agents that can't take an MCP server.

  tensile_mcp.py list [words]            the tools, one per line; words narrow the list
  tensile_mcp.py show <tool>             a tool's description and arguments
  tensile_mcp.py call <tool> '<json>'    runs it and prints what it returns

Works only inside a Tensile run (TENSILE_MCP_URL and TENSILE_MCP_TOKEN). Tensile asks the user before a tool that can
change something; wait for it. Exits 1 when the tool reports an error, 2 on wrong usage. Standard library only.
"""
import json
import os
import sys
import urllib.error
import urllib.request

WAIT = 1800


def rpc(method, params):
    url, token = os.environ.get("TENSILE_MCP_URL"), os.environ.get("TENSILE_MCP_TOKEN")
    if not url or not token:
        sys.exit("No connectors are available in this run.")
    body = json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}).encode()
    req = urllib.request.Request(url, body, {"Content-Type": "application/json", "Accept": "application/json, text/event-stream",
                                             "Authorization": "Bearer " + token})
    # The gateway is on this Mac: a proxy set for the shell must not see the call.
    opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
    try:
        with opener.open(req, timeout=WAIT) as r:
            text = r.read().decode("utf-8", "replace")
    except (urllib.error.URLError, OSError) as e:
        sys.exit(f"Tensile's connectors didn't answer: {e}")
    data = "\n".join(l[5:].strip() for l in text.splitlines() if l.startswith("data:")) or text
    msg = json.loads(data)
    if msg.get("error"):
        sys.exit(msg["error"].get("message", "The connector failed."))
    return msg["result"]


def main(a):
    if not a or a[0] not in ("list", "show", "call") or (a[0] != "list" and len(a) < 2):
        print(__doc__)
        return 2
    if a[0] == "call":
        try:
            args = json.loads(a[2]) if len(a) > 2 else {}
        except ValueError as e:
            print(f"The arguments aren't JSON: {e}")
            return 2
        r = rpc("tools/call", {"name": a[1], "arguments": args})
        for c in r.get("content") or []:
            print(c.get("text") or (c.get("resource") or {}).get("text") or c.get("uri") or f"[{c.get('type')} {c.get('mimeType', '')}]")
        if not r.get("content") and r.get("structuredContent") is not None:
            print(json.dumps(r["structuredContent"], indent=2, ensure_ascii=False))
        return 1 if r.get("isError") else 0
    tools = rpc("tools/list", {})["tools"]
    if a[0] == "show":
        t = next((t for t in tools if t["name"] == a[1]), None)
        if not t:
            print(f"No tool named {a[1]}. Run `list`.")
            return 1
        print(t["description"], json.dumps(t["inputSchema"], indent=2, ensure_ascii=False), sep="\n")
        return 0
    words = [w.lower() for w in a[1:]]
    for t in tools:
        line = f"{t['name']}: {' '.join(t['description'].split())[:160]}"
        if all(w in line.lower() for w in words):
            print(line)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
