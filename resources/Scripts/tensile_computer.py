#!/usr/bin/env python3
"""Tensile computer use: drive native macOS apps in the background through cua-driver.

Usage: tensile_computer.py '<json>'      e.g. '{"action": "capture", "app": "Finder"}'

Actions (the vocabulary of the computer-use skill):
  capture       mode=som|vision|ax  app="<app name>"        screenshot + indexed element list (#N)
  click         element=N | coordinate=[x, y]  button=left|right|middle  modifiers=[cmd,...]
  double_click / right_click / middle_click   element=N | coordinate=[x, y]
  drag          from_element=N, to_element=M | from_coordinate=[x,y], to_coordinate=[x,y]
  scroll        direction=up|down|left|right  amount=3  element=N | coordinate=[x, y]
  type          text="..."            key   keys="cmd+s" | "return" | "escape"
  set_value     element=N value="..." wait  seconds=0.5
  list_apps     list_windows          focus_app  app="<name>"  raise_window=false
Every input action accepts delivery_mode=background|foreground and capture_after=true.
Element indices belong to the latest capture; capture again after anything changes the screen.

The driver is found at $TENSILE_CUA_DRIVER, on PATH as cua-driver, in ~/.tensile/tools/CuaDriver.app or
/Applications/CuaDriver.app. Output is JSON on stdout. Standard library only.
"""
import json
import os
import shutil
import subprocess
import sys
import time

HOME = os.environ.get("TENSILE_HOME") or os.path.expanduser("~/.tensile")
STATE = os.path.join(HOME, "computer", "state.json")
SHOTS = os.path.join(HOME, "cache", "screenshots")
SESSION = "tensile"
BLOCKED_KEYS = {"cmd+ctrl+q", "cmd+shift+q", "cmd+option+shift+q", "ctrl+cmd+q"}


def driver():
    candidates = [os.environ.get("TENSILE_CUA_DRIVER"), shutil.which("cua-driver"),
                  os.path.join(HOME, "tools", "CuaDriver.app", "Contents", "MacOS", "cua-driver"),
                  "/Applications/CuaDriver.app/Contents/MacOS/cua-driver"]
    for c in candidates:
        if c and os.path.exists(c):
            return c
    raise RuntimeError("cua-driver is not installed. Install CuaDriver (github.com/trycua/cua) into "
                       "~/.tensile/tools/CuaDriver.app or /Applications, then grant it Accessibility and Screen Recording.")


def call(tool, args):
    p = subprocess.run([driver(), "call", tool, json.dumps(args)], capture_output=True, text=True, timeout=90)
    out = p.stdout.strip()
    try:
        return json.loads(out[out.find("{"):]) if "{" in out else {"ok": p.returncode == 0, "output": out or p.stderr.strip()}
    except json.JSONDecodeError:
        return {"ok": p.returncode == 0, "output": out[-4000:], "stderr": p.stderr.strip()[-2000:]}


def load():
    try:
        with open(STATE) as f:
            return json.load(f)
    except Exception:
        return {}


def save(s):
    os.makedirs(os.path.dirname(STATE), exist_ok=True)
    with open(STATE, "w") as f:
        json.dump(s, f)


def find_window(app):
    wins = call("list_windows", {}).get("windows", [])
    name = (app or "").lower()
    mine = [w for w in wins if not name or name in (w.get("app_name") or "").lower()]
    if not mine:
        raise RuntimeError(f"No window found for app {app!r}. Use list_apps / list_windows, or launch it first.")
    def score(w):
        b = w.get("bounds", {})
        return (bool(w.get("is_on_screen")), bool(w.get("on_current_space")), b.get("width", 0) * b.get("height", 0))
    return max(mine, key=score)


def capture(a, s):
    if a.get("app") or "pid" not in s:
        w = find_window(a.get("app"))
        s.update(pid=w["pid"], window_id=w["window_id"], app=w.get("app_name"))
    os.makedirs(SHOTS, exist_ok=True)
    mode = a.get("mode", "som")
    args = {"pid": s["pid"], "window_id": s["window_id"], "session": SESSION, "max_elements": int(a.get("max_elements", 400))}
    shot = None
    if mode == "ax":
        args["include_screenshot"] = False
    else:
        shot = os.path.join(SHOTS, time.strftime("capture-%Y%m%d-%H%M%S.png"))
        args["screenshot_out_file"] = shot
    r = call("get_window_state", args)
    elements = r.get("elements", [])
    s["tokens"] = {str(e["element_index"]): e.get("element_token") for e in elements if "element_index" in e}
    s["frames"] = {str(e["element_index"]): e.get("frame") for e in elements if "element_index" in e}
    s["snapshot_id"] = r.get("snapshot_id")
    lines = []
    for e in elements:
        f = e.get("frame") or {}
        label = e.get("label") or e.get("value") or ""
        lines.append(f"#{e.get('element_index')}  {e.get('role', '?')} {label!r} @ ({f.get('x', 0):.0f}, {f.get('y', 0):.0f}, {f.get('w', 0):.0f}, {f.get('h', 0):.0f})")
    out = {"app": s.get("app"), "pid": s["pid"], "window_id": s["window_id"], "elements": "\n".join(lines) if mode != "vision" else f"{len(lines)} elements (mode=vision)"}
    if shot and r.get("screenshot_file_path"):
        out["screenshot"] = r["screenshot_file_path"]
    for k in ("degraded_reason", "escalation", "window_bounds", "screenshot_scale"):
        if r.get(k):
            out[k] = r[k]
    return out


def target(a, s, key="element", coord="coordinate"):
    args = {"pid": s.get("pid"), "window_id": s.get("window_id"), "session": SESSION}
    if a.get(key) is not None:
        token = s.get("tokens", {}).get(str(a[key]))
        if not token:
            raise RuntimeError(f"Element #{a[key]} is not in the latest capture. Capture again, then use its new index.")
        args["element_token"] = token
    elif a.get(coord):
        args["x"], args["y"] = float(a[coord][0]), float(a[coord][1])
    if a.get("delivery_mode"):
        args["delivery_mode"] = a["delivery_mode"]
    if not args.get("pid"):
        raise RuntimeError("Capture an app first (action=capture, app=...).")
    return args


def center(s, idx):
    f = s.get("frames", {}).get(str(idx))
    if not f:
        raise RuntimeError(f"Element #{idx} is not in the latest capture.")
    return f["x"] + f["w"] / 2, f["y"] + f["h"] / 2


def act(a):
    s = load()
    action = a.get("action")
    if action == "capture":
        r = capture(a, s)
    elif action == "list_apps":
        r = call("list_apps", {})
    elif action == "list_windows":
        r = call("list_windows", {})
    elif action == "focus_app":
        w = find_window(a.get("app"))
        s.update(pid=w["pid"], window_id=w["window_id"], app=w.get("app_name"), tokens={}, frames={})
        r = call("bring_to_front", {"pid": w["pid"], "window_id": w["window_id"]}) if a.get("raise_window") else {"ok": True, "focused": w.get("app_name")}
    elif action in ("click", "middle_click"):
        args = target(a, s)
        args["button"] = "middle" if action == "middle_click" else a.get("button", "left")
        if a.get("modifiers"):
            args["modifier"] = a["modifiers"]
        r = call("click", args)
    elif action == "double_click":
        r = call("double_click", target(a, s))
    elif action == "right_click":
        args = target(a, s)
        if a.get("modifiers"):
            args["modifier"] = a["modifiers"]
        r = call("right_click", args)
    elif action == "drag":
        fx, fy = center(s, a["from_element"]) if a.get("from_element") is not None else a["from_coordinate"]
        tx, ty = center(s, a["to_element"]) if a.get("to_element") is not None else a["to_coordinate"]
        args = {"pid": s.get("pid"), "window_id": s.get("window_id"), "session": SESSION,
                "from_x": fx, "from_y": fy, "to_x": tx, "to_y": ty}
        if a.get("delivery_mode"):
            args["delivery_mode"] = a["delivery_mode"]
        r = call("drag", args)
    elif action == "scroll":
        args = target(a, s)
        args.update(direction=a.get("direction", "down"), amount=int(a.get("amount", 3)))
        r = call("scroll", args)
    elif action == "type":
        args = target(a, s)
        args["text"] = a.get("text", "")
        r = call("type_text", args)
    elif action == "key":
        keys = str(a.get("keys", "")).lower().replace(" ", "")
        if keys in BLOCKED_KEYS:
            raise RuntimeError("That shortcut (log out / lock) is blocked.")
        args = target(a, s)
        parts = [k for k in keys.split("+") if k]
        if len(parts) > 1:
            args["keys"] = parts
            r = call("hotkey", args)
        else:
            args["key"] = parts[0] if parts else "return"
            r = call("press_key", args)
    elif action == "set_value":
        args = target(a, s)
        args["value"] = str(a.get("value", ""))
        r = call("set_value", args)
    elif action == "wait":
        time.sleep(min(float(a.get("seconds", 0.5)), 30))
        r = {"ok": True}
    else:
        raise RuntimeError(f"Unknown action {action!r}. See --help.")
    save(s)
    if a.get("capture_after") and action != "capture":
        time.sleep(0.4)
        r = {"result": r, "capture": capture({"mode": a.get("mode", "som")}, s)}
        save(s)
    return r


def _permission(kind, what):
    """The user's permission gate (tensile_permissions.py). Fails closed when the gate is missing."""
    sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
    try:
        import tensile_permissions
    except ImportError:
        return False, "Tensile's permission gate (tensile_permissions.py) is missing; reinstall Tensile Studio."
    return tensile_permissions.check(kind, what)


def main(argv):
    if not argv or argv[0] in ("-h", "--help"):
        print(__doc__)
        return 0
    try:
        a = json.loads(argv[0]) if argv[0].strip().startswith("{") else {"action": argv[0], **{k: v for k, v in (p.split("=", 1) for p in argv[1:])}}
        ok, why = _permission("computer", json.dumps(a, ensure_ascii=False))
        if not ok:
            print(json.dumps({"error": "permission denied: " + why}))
            return 3
        print(json.dumps(act(a), ensure_ascii=False, indent=1)[:60000])
        return 0
    except Exception as e:
        print(json.dumps({"error": str(e)}))
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
