#!/usr/bin/env python3
"""Run a shell command outside the agent's sandbox, after the user approves it in Tensile Studio.

    python3 ~/.tensile/bin/tensile_run.py [--cwd DIR] [--timeout SECONDS] -- 'command'

Agent CLIs that can't ask for approval themselves (Codex's sandbox, Grok Build, Antigravity, OpenCode and Gemini CLI
in their headless modes) refuse commands outside the project or off their allow-list. This script files a "command"
request (tensile_permissions.py protocol): Tensile Studio shows the user the exact command and folder, and only when
they allow it does the APP run it (outside any sandbox, with the user's login PATH) and hand back the output. The
script prints that output and exits with the command's exit code; 3 means it was denied or nobody could answer.
"Allow for this chat" and "Always allow" are checked by the app, never by this script, so a sandboxed agent can't
approve itself. Standard library only.
"""
import json
import os
import sys
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import tensile_permissions as gate  # noqa: E402

KIND = "command"


def parse(argv):
    cwd, timeout, rest = os.getcwd(), 600, []
    i = 0
    while i < len(argv):
        a = argv[i]
        if a == "--":
            rest = argv[i + 1:]
            break
        if a == "--cwd" and i + 1 < len(argv):
            cwd = argv[i + 1]
            i += 2
            continue
        if a == "--timeout" and i + 1 < len(argv):
            try:
                timeout = max(1, min(3600, int(float(argv[i + 1]))))
            except ValueError:
                pass
            i += 2
            continue
        if a in ("-h", "--help"):
            return None
        rest = argv[i:]
        break
    command = " ".join(rest).strip()
    if not command:
        return None
    return os.path.abspath(os.path.expanduser(cwd)), timeout, command


def main():
    args = parse(sys.argv[1:])
    if args is None:
        print(__doc__)
        return 2
    cwd, timeout, command = args
    if not os.path.isdir(cwd):
        print(f"No such folder: {cwd}")
        return 2
    if gate.policy(KIND) == "deny":
        print(gate.turned_off(KIND))
        return 3
    extra = {"exec": {"command": command, "cwd": cwd, "timeout": timeout},
             "token": os.environ.get("TENSILE_RUN_TOKEN")}
    what = f"{command}\n\n# runs in {cwd}"
    decision, rid = gate.ask(KIND, what, extra=extra)
    ok, why = gate.verdict(KIND, decision)
    if not ok or rid is None:
        print(why)
        return 3
    # Allowed: the app is running the command now. Wait for its result.
    results = os.path.join(gate.DIR, "results", rid + ".json")
    deadline = time.time() + timeout + 30
    while time.time() < deadline:
        if os.path.exists(results):
            try:
                with open(results) as f:
                    r = json.load(f)
            except (OSError, ValueError):
                time.sleep(0.2)
                continue
            try:
                os.remove(results)
            except OSError:
                pass   # a sandbox may not let us; the app clears old results
            out = r.get("output") or ""
            if out:
                sys.stdout.write(out if out.endswith("\n") else out + "\n")
            if r.get("timed_out"):
                print(f"[stopped after {timeout} s]")
            print(f"[exit code {r.get('exit_code')}; run by Tensile Studio outside the sandbox, {why}]")
            code = r.get("exit_code")
            return code if isinstance(code, int) and 0 <= code < 256 else 1
        if not gate._alive_settled():
            print("Tensile Studio closed before the command finished; its result is unknown.")
            return 3
        time.sleep(0.25)
    print(f"No result from Tensile Studio after {timeout} s.")
    return 3


if __name__ == "__main__":
    sys.exit(main())
