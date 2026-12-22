#!/usr/bin/env python3
"""Tensile permission prompt for Claude Code (a stdio MCP server, standard library only).

Headless Claude Code (`claude -p`) has nobody to ask when a tool call needs approval: a command that isn't
pre-approved, a file outside the project, a skill. Tensile passes
    --mcp-config '{"mcpServers": {"tensile": {"command": "python3", "args": ["<this file>"]}}}'
    --permission-prompt-tool mcp__tensile__approve
so Claude Code calls the `approve` tool below instead. It asks the user through Tensile Studio's permission card
(tensile_permissions.py, kind "command") and answers {"behavior": "allow", "updatedInput": ...} or
{"behavior": "deny", "message": ...}. "Allow for this chat" and "Always allow" are remembered by the gate, so the next
call in that chat goes through without asking.
"""
import json
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tensile_permissions as gate  # noqa: E402

TOOL = "approve"
SCHEMA = {
    "type": "object",
    "properties": {
        "tool_name": {"type": "string", "description": "The tool Claude Code wants to use"},
        "input": {"type": "object", "description": "Its input"},
        "tool_use_id": {"type": "string", "description": "The tool call id"},
    },
    "required": ["tool_name", "input"],
}
FILE_TOOLS = ("Write", "Edit", "MultiEdit", "NotebookEdit", "Read")


def describe(tool, args):
    """What the user sees on the permission card: the command or file, not raw JSON when there is a better form."""
    if not isinstance(args, dict):
        args = {}
    if tool == "Bash":
        cmd = str(args.get("command") or "")
        desc = str(args.get("description") or "").strip()
        return f"{cmd}\n\n# {desc}" if desc else cmd
    if tool in FILE_TOOLS:
        path = args.get("file_path") or args.get("notebook_path") or args.get("path") or ""
        verb = {"Write": "Write", "Read": "Read"}.get(tool, "Edit")
        body = args.get("content") if tool == "Write" else args.get("new_string")
        out = f"{verb} {path}"
        if isinstance(body, str) and body:
            out += "\n\n" + body
        return out
    if tool == "Skill":
        return f"Use the skill {args.get('skill') or args.get('name') or json.dumps(args)}"
    if tool in ("WebFetch", "WebSearch"):
        return f"{tool} {args.get('url') or args.get('query') or ''}".strip()
    return f"{tool} {json.dumps(args, indent=2, ensure_ascii=False)}"


def decide(tool, args):
    ok, reason = gate.check("command", describe(tool, args))
    if ok:
        return {"behavior": "allow", "updatedInput": args if isinstance(args, dict) else {}}
    return {"behavior": "deny", "message": reason}


def reply(rid, result=None, error=None):
    msg = {"jsonrpc": "2.0", "id": rid}
    if error is not None:
        msg["error"] = error
    else:
        msg["result"] = result
    sys.stdout.write(json.dumps(msg) + "\n")
    sys.stdout.flush()


def handle(msg):
    method, rid, params = msg.get("method"), msg.get("id"), msg.get("params") or {}
    if rid is None:
        return  # notifications (initialized, cancelled) need no answer
    if method == "initialize":
        reply(rid, {"protocolVersion": params.get("protocolVersion") or "2025-06-18",
                    "capabilities": {"tools": {}},
                    "serverInfo": {"name": "tensile", "version": "1.0"}})
    elif method == "ping":
        reply(rid, {})
    elif method == "tools/list":
        reply(rid, {"tools": [{"name": TOOL, "description": "Ask the Tensile Studio user to approve a tool call.",
                               "inputSchema": SCHEMA}]})
    elif method == "tools/call":
        if params.get("name") != TOOL:
            reply(rid, error={"code": -32602, "message": f"unknown tool {params.get('name')}"})
            return
        a = params.get("arguments") or {}
        try:
            result = decide(str(a.get("tool_name") or "tool"), a.get("input") or {})
        except Exception as e:  # fail closed: a broken gate never allows
            result = {"behavior": "deny", "message": f"Tensile couldn't ask the user ({e})."}
        reply(rid, {"content": [{"type": "text", "text": json.dumps(result)}]})
    else:
        reply(rid, error={"code": -32601, "message": f"method not found: {method}"})


def main():
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except ValueError:
            continue
        if isinstance(msg, dict):
            handle(msg)


if __name__ == "__main__":
    main()
