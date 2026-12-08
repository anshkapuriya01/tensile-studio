#!/usr/bin/env python3
"""Tensile permission gate for the browser and computer tools (script side).

tensile_browser.py and tensile_computer.py call require("browser" | "computer", what) before doing anything.
The protocol (files in $TENSILE_HOME/permissions, see ControlPermissions.swift):
  policy.json           {"browser": "ask", "computer": "ask"}  ask (default) | allow | deny
  grants/<kind>--<chat> the user allowed this chat
  requests/<id>.json    written here; Tensile Studio shows the user a prompt
  answers/<id>.json     {"decision": "once" | "thread" | "always" | "deny"} written by the app
  app.alive             the app's heartbeat; without it nobody can answer, so asking fails fast

Environment: TENSILE_THREAD / TENSILE_RUN_ID (the chat), TENSILE_AGENT (shown to the user),
TENSILE_PERMISSION_TIMEOUT (seconds to wait for an answer, default 300). Standard library only.
"""
import json
import os
import re
import sys
import time
import uuid

HOME = os.environ.get("TENSILE_HOME") or os.path.expanduser("~/.tensile")
DIR = os.path.join(HOME, "permissions")
KINDS = {"browser": "Browser control", "computer": "Computer control"}
WHAT_LIMIT = 1500


class Denied(Exception):
    pass


def _safe(s):
    return re.sub(r"[^A-Za-z0-9_-]", "_", s)[:120]


def policy(kind):
    try:
        with open(os.path.join(DIR, "policy.json")) as f:
            p = json.load(f).get(kind, "ask")
        return p if p in ("ask", "allow", "deny") else "ask"
    except Exception:
        return "ask"


def _thread():
    return os.environ.get("TENSILE_THREAD") or os.environ.get("TENSILE_RUN_ID") or ""


def _app_alive():
    try:
        with open(os.path.join(DIR, "app.alive")) as f:
            return time.time() - float(f.read().strip() or 0) < 15
    except Exception:
        return False


def check(kind, what="", timeout=None):
    """Returns (allowed, reason)."""
    p = policy(kind)
    if p == "allow":
        return True, "allowed in Settings"
    if p == "deny":
        return False, (f"{KINDS[kind]} is turned off in Tensile Studio (Settings > Agent tools). "
                       "Don't retry; carry on without it or tell the user what you needed it for.")
    thread = _thread()
    if thread and os.path.exists(os.path.join(DIR, "grants", f"{kind}--{_safe(thread)}")):
        return True, "allowed for this chat"
    if not _app_alive():
        return False, (f"{KINDS[kind]} needs the user's permission, and Tensile Studio isn't open to ask them. "
                       f"Open Tensile Studio, or allow it with `studioctl permissions {kind} allow`.")
    rid = uuid.uuid4().hex
    what = what or ""
    if len(what) > WHAT_LIMIT:
        # The user approves what they see: say that the rest is hidden (padding could push the real code out of view).
        what = what[:WHAT_LIMIT] + f"\n… ({len(what) - WHAT_LIMIT} more characters not shown)"
    req = {"id": rid, "kind": kind, "what": what, "agent": os.environ.get("TENSILE_AGENT"),
           "thread": thread or None, "workspace": os.getcwd(), "created": time.time()}
    os.makedirs(os.path.join(DIR, "requests"), exist_ok=True)
    try:
        os.makedirs(os.path.join(DIR, "answers"), exist_ok=True)
    except OSError:
        pass   # inside an agent sandbox that may write only requests/; the app creates answers/
    req_path = os.path.join(DIR, "requests", rid + ".json")
    ans_path = os.path.join(DIR, "answers", rid + ".json")
    tmp = req_path + ".tmp"
    with open(tmp, "w") as f:
        json.dump(req, f)
    os.replace(tmp, req_path)
    limit = float(timeout or os.environ.get("TENSILE_PERMISSION_TIMEOUT") or 300)
    deadline = time.time() + limit
    decision = None
    try:
        while time.time() < deadline:
            if os.path.exists(ans_path):
                try:
                    with open(ans_path) as f:
                        decision = json.load(f).get("decision")
                    break
                except (OSError, ValueError):
                    pass   # the app is still writing it
            if not _app_alive():
                break
            time.sleep(0.25)
    finally:
        for pth in (req_path, ans_path):
            try:
                os.remove(pth)
            except OSError:
                pass
    if decision in ("once", "thread", "always"):
        return True, {"once": "allowed once", "thread": "allowed for this chat", "always": "always allowed"}[decision]
    if decision == "deny":
        return False, (f"The user denied {KINDS[kind].lower()}. Don't retry or work around it; carry on without it "
                       "or tell the user what you needed it for.")
    return False, (f"The user didn't answer the {KINDS[kind].lower()} permission prompt. "
                   "Ask them in your reply instead of retrying.")


def require(kind, what=""):
    ok, reason = check(kind, what)
    if not ok:
        raise Denied(reason)
    return reason


if __name__ == "__main__":
    # tensile_permissions.py <browser|computer> [what]   exits 0 when allowed, 3 when not
    if len(sys.argv) < 2 or sys.argv[1] not in KINDS:
        print(__doc__)
        sys.exit(2)
    ok, why = check(sys.argv[1], " ".join(sys.argv[2:]))
    print(json.dumps({"allowed": ok, "reason": why}))
    sys.exit(0 if ok else 3)
