#!/usr/bin/env python3
"""Tensile browser: drive a browser over the DevTools protocol. The browser keeps running between calls, so tabs,
logins and page state persist.

Engines: Obscura (github.com/h4ckf0r0day/obscura, Apache-2.0), a headless browser built for agents that starts in
milliseconds and uses a fraction of Chrome's memory, is used when it is installed; otherwise, or when the window must
be visible, Chrome (or another Chromium browser).

Usage:
  tensile_browser.py -c 'goto_url("https://example.com"); print(page_info())'
  tensile_browser.py -f steps.py
  tensile_browser.py --stop            close the browser Tensile started

Helpers available to the code (all synchronous):
  new_tab(url)            open a new tab and make it current        goto_url(url)       navigate the current tab
  wait_for_load(t=15)     wait until the page finished loading      page_info()         url, title, size, scroll, text excerpt
  js(expr)                evaluate JavaScript, return the value     fill_input(sel, text)  focus a field and type into it
  click(sel)              click the element matching a CSS selector click_at_xy(x, y)   click viewport coordinates
  press_key(key)          Enter, Tab, Escape, ArrowDown...          scroll_by(dy)       scroll the page
  capture_screenshot(path=None, full_page=False) -> path of a PNG   set_viewport(w, h, mobile=False)
  tabs()                  list open tabs                            switch_tab(i)       make tab i current
  cdp(method, **params)   raw DevTools call on the current tab      ensure_real_tab()   recover from a closed tab
  markdown(chars=20000)   the page as Markdown (compact; prefer it to page_info() for reading long pages)
  browser_engine()        "obscura" or "chrome"

Environment: TENSILE_BROWSER_ENGINE=auto|obscura|chrome (auto: Obscura when installed), TENSILE_BROWSER_HEADED=1 to
show a Chrome window (Obscura is headless), TENSILE_OBSCURA (path to the obscura binary), TENSILE_BROWSER (path to a
Chromium browser), TENSILE_HOME (default ~/.tensile). Standard library only.
"""
import base64
import json
import os
import shutil
import socket
import struct
import subprocess
import sys
import threading
import time
import urllib.request

HOME = os.environ.get("TENSILE_HOME") or os.path.expanduser("~/.tensile")
STATE = os.path.join(HOME, "browser", "state.json")
PROFILE = os.path.join(HOME, "browser", "profile")
SHOTS = os.path.join(HOME, "cache", "screenshots")
PORT = int(os.environ.get("TENSILE_BROWSER_PORT", "9333"))   # Chrome's DevTools port
OBSCURA_PORT = PORT + 2                                        # obscura serve (CDP)
BROKER_PORT = PORT + 1                                         # the broker that keeps Obscura's tabs alive
OBSCURA_STORAGE = os.path.join(HOME, "browser", "obscura")    # cookies and storage between sessions
BROKER_IDLE = 30 * 60                                          # seconds without calls before the broker exits
CANDIDATES = [
    "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
    "/Applications/Chromium.app/Contents/MacOS/Chromium",
    "/Applications/Brave Browser.app/Contents/MacOS/Brave Browser",
    "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
]


# ---------- minimal WebSocket client (RFC 6455, text frames) ----------

class WS:
    def __init__(self, url, timeout=60):
        assert url.startswith("ws://")
        rest = url[5:]
        hostport, path = rest.split("/", 1)
        host, port = hostport.split(":")
        self.sock = socket.create_connection((host, int(port)), timeout=timeout)
        key = base64.b64encode(os.urandom(16)).decode()
        req = (f"GET /{path} HTTP/1.1\r\nHost: {hostport}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n"
               f"Sec-WebSocket-Key: {key}\r\nSec-WebSocket-Version: 13\r\n\r\n")
        self.sock.sendall(req.encode())
        resp = b""
        while b"\r\n\r\n" not in resp:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise ConnectionError("browser closed the connection during the handshake")
            resp += chunk
        head, self.buf = resp.split(b"\r\n\r\n", 1)
        if b" 101 " not in head.split(b"\r\n")[0]:
            raise ConnectionError(head.decode(errors="replace"))

    def send(self, text):
        data = text.encode()
        header = bytearray([0x81])
        n = len(data)
        if n < 126:
            header.append(0x80 | n)
        elif n < 65536:
            header.append(0x80 | 126); header += struct.pack(">H", n)
        else:
            header.append(0x80 | 127); header += struct.pack(">Q", n)
        mask = os.urandom(4)
        header += mask
        self.sock.sendall(bytes(header) + bytes(b ^ mask[i % 4] for i, b in enumerate(data)))

    def _read(self, n):
        while len(self.buf) < n:
            chunk = self.sock.recv(max(65536, n - len(self.buf)))
            if not chunk:
                raise ConnectionError("browser connection closed")
            self.buf += chunk
        out, self.buf = self.buf[:n], self.buf[n:]
        return out

    def recv(self):
        message = b""
        while True:
            b1, b2 = self._read(2)
            op, n = b1 & 0x0F, b2 & 0x7F
            if n == 126:
                n = struct.unpack(">H", self._read(2))[0]
            elif n == 127:
                n = struct.unpack(">Q", self._read(8))[0]
            if b2 & 0x80:
                mask = self._read(4)
                payload = bytes(b ^ mask[i % 4] for i, b in enumerate(self._read(n)))
            else:
                payload = self._read(n)
            if op == 0x8:
                raise ConnectionError("browser closed the connection")
            if op == 0x9:  # ping -> pong
                continue
            if op in (0x1, 0x2, 0x0):
                message += payload
                if b1 & 0x80:
                    return message.decode("utf-8", "replace")

    def close(self):
        try:
            self.sock.close()
        except Exception:
            pass


# ---------- engine choice ----------

def _obscura_binary():
    for b in (os.environ.get("TENSILE_OBSCURA"), os.path.join(HOME, "tools", "obscura", "obscura"), shutil.which("obscura")):
        if b and os.path.isfile(b) and os.access(b, os.X_OK):
            return b
    return None


def _engine():
    want = (os.environ.get("TENSILE_BROWSER_ENGINE") or "auto").strip().lower()
    if os.environ.get("TENSILE_BROWSER_HEADED") == "1":
        return "chrome"      # Obscura has no window
    if want == "chrome":
        return "chrome"
    if _obscura_binary():
        return "obscura"
    if want == "obscura":
        print("NOTE Obscura is not installed (Tensile > Library > Tools); using Chrome.", file=sys.stderr)
    return "chrome"


def _load_state():
    try:
        with open(STATE) as f:
            return json.load(f)
    except Exception:
        return {}


def _save_state(s):
    os.makedirs(os.path.dirname(STATE), exist_ok=True)
    with open(STATE, "w") as f:
        json.dump(s, f)


# ---------- Chrome ----------

def _get(path, port=None):
    with urllib.request.urlopen(f"http://127.0.0.1:{port or PORT}{path}", timeout=3) as r:
        return json.loads(r.read().decode())


def _alive(port=None):
    try:
        _get("/json/version", port)
        return True
    except Exception:
        return False


def _binary():
    b = os.environ.get("TENSILE_BROWSER")
    if b and os.path.exists(b):
        return b
    for c in CANDIDATES:
        if os.path.exists(c):
            return c
    raise RuntimeError("No Chromium browser found (install Google Chrome, or set TENSILE_BROWSER).")


def _launch():
    os.makedirs(PROFILE, exist_ok=True)
    args = [_binary(), f"--remote-debugging-port={PORT}", f"--user-data-dir={PROFILE}", "--no-first-run",
            "--no-default-browser-check", "--disable-features=Translate", "--window-size=1440,900", "about:blank"]
    if os.environ.get("TENSILE_BROWSER_HEADED") != "1":
        args.insert(1, "--headless=new")
    subprocess.Popen(args, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, start_new_session=True)
    for _ in range(100):
        if _alive():
            return
        time.sleep(0.1)
    raise RuntimeError("The browser did not open its DevTools port.")


def _get_put(path):
    req = urllib.request.Request(f"http://127.0.0.1:{PORT}{path}", method="PUT")
    with urllib.request.urlopen(req, timeout=5) as r:
        return json.loads(r.read().decode())


class ChromeSession:
    """One WebSocket per page target; Chrome keeps the targets alive between processes."""
    engine = "chrome"

    def __init__(self):
        if not _alive():
            _launch()
        self.ws = None
        self.target = None
        self.next_id = 0
        st = _load_state()
        self.attach(st.get("target") if st.get("engine", "chrome") == "chrome" else None)

    def pages(self):
        return [{"id": t["id"], "title": t.get("title"), "url": t.get("url")} for t in _get("/json/list") if t.get("type") == "page"]

    def new_target(self, url):
        return _get_put("/json/new?" + url)["id"]

    def attach(self, target_id=None):
        pages = [t for t in _get("/json/list") if t.get("type") == "page"]
        page = next((p for p in pages if p["id"] == target_id), None) or (pages[0] if pages else None)
        if page is None:
            page = _get_put("/json/new?about:blank")
        if self.ws:
            self.ws.close()
        self.ws = WS(page["webSocketDebuggerUrl"])
        self.target = page["id"]
        _save_state({"engine": "chrome", "target": self.target})
        for domain in ("Page.enable", "Runtime.enable"):
            self.call(domain)

    def call(self, method, timeout=60, **params):
        self.next_id += 1
        mid = self.next_id
        self.ws.send(json.dumps({"id": mid, "method": method, "params": params}))
        deadline = time.time() + timeout
        while time.time() < deadline:
            msg = json.loads(self.ws.recv())
            if msg.get("id") == mid:
                if "error" in msg:
                    raise RuntimeError(f"{method}: {msg['error'].get('message')}")
                return msg.get("result", {})
        raise TimeoutError(method)

    def stop(self):
        try:
            self.call("Browser.close")
        except Exception:
            pass


# ---------- Obscura ----------
# Obscura closes a client's tabs when its connection ends, and every helper call is a new process. A small broker
# (this script with --broker) owns `obscura serve` and one long-lived connection, so tabs, logins and page state
# survive between calls the way they do in Chrome. Calls reach it as JSON lines on 127.0.0.1:BROKER_PORT.

def _broker_call(req, timeout=60):
    with socket.create_connection(("127.0.0.1", BROKER_PORT), timeout=timeout + 5) as c:
        c.sendall((json.dumps(req) + "\n").encode())
        buf = b""
        while not buf.endswith(b"\n"):
            chunk = c.recv(1 << 20)
            if not chunk:
                break
            buf += chunk
    if not buf:
        raise ConnectionError("the Obscura broker closed the connection")
    return json.loads(buf.decode())


def _broker_alive():
    try:
        return _broker_call({"method": "_ping"}, timeout=2).get("result") == "pong"
    except Exception:
        return False


def _start_broker():
    os.makedirs(os.path.join(HOME, "browser"), exist_ok=True)
    log = open(os.path.join(HOME, "browser", "obscura.log"), "ab")
    subprocess.Popen([sys.executable, os.path.abspath(__file__), "--broker"], stdin=subprocess.DEVNULL, stdout=log, stderr=log,
                     start_new_session=True, env=os.environ.copy())
    for _ in range(150):
        if _broker_alive():
            return
        time.sleep(0.1)
    raise RuntimeError("Obscura did not start (see ~/.tensile/browser/obscura.log).")


class ObscuraSession:
    engine = "obscura"

    def __init__(self):
        if not _broker_alive():
            _start_broker()
        self.target = None
        self.sid = None
        st = _load_state()
        if st.get("engine") == "obscura" and st.get("session"):
            self.target, self.sid = st.get("target"), st.get("session")
            try:
                self.call("Runtime.evaluate", timeout=10, expression="1", returnByValue=True)
                return
            except Exception:
                self.target = self.sid = None
        self.attach(st.get("target") if st.get("engine") == "obscura" else None)

    def _raw(self, method, session=None, timeout=60, **params):
        r = _broker_call({"method": method, "params": params, "sessionId": session, "timeout": timeout}, timeout)
        if "error" in r:
            raise RuntimeError(f"{method}: {r['error'].get('message')}")
        return r.get("result", {})

    def pages(self):
        infos = self._raw("Target.getTargets").get("targetInfos", [])
        return [{"id": t["targetId"], "title": t.get("title"), "url": t.get("url")} for t in infos if t.get("type", "page") == "page"]

    def new_target(self, url):
        return self._raw("Target.createTarget", url=url)["targetId"]

    def attach(self, target_id=None):
        ids = [p["id"] for p in self.pages()]
        if target_id not in ids:
            target_id = ids[0] if ids else self.new_target("about:blank")
        self.sid = self._raw("Target.attachToTarget", targetId=target_id, flatten=True)["sessionId"]
        self.target = target_id
        _save_state({"engine": "obscura", "target": self.target, "session": self.sid})
        for domain in ("Page.enable", "Runtime.enable"):
            self.call(domain)

    def call(self, method, timeout=60, **params):
        return self._raw(method, self.sid, timeout, **params)

    def stop(self):
        try:
            _broker_call({"method": "_shutdown"}, timeout=5)
        except Exception:
            pass


def broker():
    """Owns `obscura serve` and one connection to it; forwards JSON-line requests until idle for BROKER_IDLE."""
    import socketserver
    binary = _obscura_binary()
    if not binary:
        print("obscura binary not found", file=sys.stderr)
        return 2
    os.makedirs(OBSCURA_STORAGE, exist_ok=True)
    env = os.environ.copy()
    env.setdefault("OBSCURA_SCRIPT_DEADLINE_MS", "45000")
    proc = subprocess.Popen([binary, "--allow-private-network", "--storage-dir", OBSCURA_STORAGE, "serve", "--port", str(OBSCURA_PORT)],
                            stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=sys.stderr, env=env)
    for _ in range(100):
        if _alive(OBSCURA_PORT):
            break
        if proc.poll() is not None:
            print(f"obscura exited with {proc.returncode}", file=sys.stderr)
            return 1
        time.sleep(0.1)
    else:
        proc.kill()
        return 1
    ws = WS(_get("/json/version", OBSCURA_PORT)["webSocketDebuggerUrl"], timeout=None)
    ws.sock.settimeout(None)
    lock, cv = threading.Lock(), threading.Condition()
    pending, results = set(), {}
    state = {"next": 0, "last": time.time(), "done": False}

    def reader():
        try:
            while True:
                msg = json.loads(ws.recv())
                if "id" in msg:
                    with cv:
                        if msg["id"] in pending:
                            results[msg["id"]] = msg
                            cv.notify_all()
        except Exception:
            state["done"] = True
            with cv:
                cv.notify_all()

    threading.Thread(target=reader, daemon=True).start()

    class Handler(socketserver.StreamRequestHandler):
        def handle(self):
            line = self.rfile.readline()
            if not line:
                return
            req = json.loads(line.decode())
            state["last"] = time.time()
            m = req.get("method")
            if m == "_ping":
                out = {"result": "pong"}
            elif m == "_shutdown":
                out = {"result": "bye"}
                state["done"] = True
            else:
                with cv:
                    state["next"] += 1
                    mid = state["next"]
                    pending.add(mid)
                msg = {"id": mid, "method": m, "params": req.get("params") or {}}
                if req.get("sessionId"):
                    msg["sessionId"] = req["sessionId"]
                with lock:
                    ws.send(json.dumps(msg))
                deadline = time.time() + float(req.get("timeout") or 60)
                with cv:
                    while mid not in results and not state["done"] and time.time() < deadline:
                        cv.wait(timeout=0.5)
                    pending.discard(mid)
                    got = results.pop(mid, None)
                out = got or {"error": {"message": "Obscura stopped" if state["done"] else f"timed out after {req.get('timeout') or 60} s"}}
            self.wfile.write((json.dumps(out) + "\n").encode())

    class Server(socketserver.ThreadingTCPServer):
        allow_reuse_address = True
        daemon_threads = True

    srv = Server(("127.0.0.1", BROKER_PORT), Handler)
    threading.Thread(target=srv.serve_forever, daemon=True).start()
    try:
        while not state["done"] and proc.poll() is None and time.time() - state["last"] < BROKER_IDLE:
            time.sleep(0.5)
    finally:
        srv.shutdown()
        ws.close()
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except Exception:
            proc.kill()
    return 0


_S = None


def _s():
    global _S
    if _S is None:
        if _engine() == "obscura":
            try:
                _S = ObscuraSession()
            except Exception as e:
                print(f"NOTE Obscura failed ({e}); using Chrome.", file=sys.stderr)
                _S = ChromeSession()
        else:
            _S = ChromeSession()
    return _S


# ---------- helpers ----------

def browser_engine():
    return _s().engine


def cdp(method, **params):
    return _s().call(method, **params)


def js(expr):
    r = cdp("Runtime.evaluate", expression=expr, returnByValue=True, awaitPromise=True)
    if "exceptionDetails" in r:
        d = r["exceptionDetails"]
        raise RuntimeError("JS error: " + (d.get("exception", {}).get("description") or d.get("text", "")))
    return r.get("result", {}).get("value")


def wait_for_load(timeout=15):
    end = time.time() + timeout
    while time.time() < end:
        try:
            if js("document.readyState") == "complete":
                time.sleep(0.3)
                return True
        except Exception:
            pass
        time.sleep(0.25)
    return False


def goto_url(url):
    cdp("Page.navigate", url=url)
    wait_for_load()
    return page_info()


def new_tab(url="about:blank"):
    s = _s()
    s.attach(s.new_target(url))
    wait_for_load()
    return page_info()


def tabs():
    s = _s()
    return [{"index": i, "title": p.get("title"), "url": p.get("url"), "current": p["id"] == s.target}
            for i, p in enumerate(s.pages())]


def switch_tab(i):
    s = _s()
    s.attach(s.pages()[i]["id"])
    return page_info()


def ensure_real_tab():
    s = _s()
    pages = [p for p in s.pages() if not (p.get("url") or "").startswith(("chrome://", "devtools://"))]
    s.attach(pages[0]["id"] if pages else None)
    return page_info()


def page_info(chars=3000):
    return js("""(() => ({url: location.href, title: document.title,
      viewport: [innerWidth, innerHeight], scroll: [scrollX, scrollY],
      page: [document.documentElement.scrollWidth, document.documentElement.scrollHeight],
      text: (document.body ? document.body.innerText : '').slice(0, %d)}))()""" % chars)


def markdown(chars=20000):
    """The current page as Markdown: Obscura converts the DOM natively; on Chrome this is the page's visible text."""
    text = None
    if _s().engine == "obscura":
        try:
            text = cdp("LP.getMarkdown").get("markdown")
        except Exception:
            text = None
    if text is None:
        text = js("document.body ? document.body.innerText : ''") or ""
    return text if len(text) <= chars else text[:chars] + f"\n\n[... {len(text) - chars} more characters]"


def click(selector):
    box = js("""(() => { const e = document.querySelector(%s); if (!e) return null;
      e.scrollIntoView({block: 'center'}); const r = e.getBoundingClientRect();
      return [r.left + r.width / 2, r.top + r.height / 2]; })()""" % json.dumps(selector))
    if not box:
        raise RuntimeError(f"No element matches {selector}")
    click_at_xy(*box)
    return True


def click_at_xy(x, y):
    for t in ("mousePressed", "mouseReleased"):
        cdp("Input.dispatchMouseEvent", type=t, x=x, y=y, button="left", clickCount=1)
    time.sleep(0.2)
    return True


def fill_input(selector, text):
    ok = js("""(() => { const e = document.querySelector(%s); if (!e) return false; e.focus();
      if ('value' in e) { e.value = ''; e.dispatchEvent(new Event('input', {bubbles: true})); } return true; })()""" % json.dumps(selector))
    if not ok:
        raise RuntimeError(f"No element matches {selector}")
    cdp("Input.insertText", text=text)
    js("""(() => { const e = document.querySelector(%s); e && e.dispatchEvent(new Event('change', {bubbles: true})); })()""" % json.dumps(selector))
    return True


KEYS = {"Enter": 13, "Tab": 9, "Escape": 27, "Backspace": 8, "ArrowDown": 40, "ArrowUp": 38, "ArrowLeft": 37, "ArrowRight": 39, "Space": 32}


def press_key(key):
    code = KEYS.get(key, 0)
    text = "\r" if key == "Enter" else (" " if key == "Space" else "")
    cdp("Input.dispatchKeyEvent", type="keyDown", key=key, windowsVirtualKeyCode=code, text=text)
    cdp("Input.dispatchKeyEvent", type="keyUp", key=key, windowsVirtualKeyCode=code)
    return True


def scroll_by(dy=600):
    js(f"window.scrollBy(0, {int(dy)})")
    time.sleep(0.2)
    return js("[scrollX, scrollY]")


def set_viewport(width, height, mobile=False, scale=1):
    cdp("Emulation.setDeviceMetricsOverride", width=int(width), height=int(height), deviceScaleFactor=scale, mobile=bool(mobile))
    return True


def capture_screenshot(path=None, full_page=False):
    os.makedirs(SHOTS, exist_ok=True)
    path = path or os.path.join(SHOTS, time.strftime("shot-%Y%m%d-%H%M%S.png"))
    params = {"format": "png"}
    if full_page:
        params["captureBeyondViewport"] = True
        w, h = js("[document.documentElement.scrollWidth, document.documentElement.scrollHeight]")
        params["clip"] = {"x": 0, "y": 0, "width": w, "height": min(h, 16000), "scale": 1}
    data = cdp("Page.captureScreenshot", **params)["data"]
    with open(path, "wb") as f:
        f.write(base64.b64decode(data))
    print(f"SCREENSHOT {path}")
    return path


def stop():
    """Closes the browser Tensile started (both engines)."""
    if _broker_alive():
        try:
            _broker_call({"method": "_shutdown"}, timeout=5)
        except Exception:
            pass
    if _alive():
        try:
            ChromeSession().stop()
        except Exception:
            pass
    _save_state({})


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
    if argv[0] == "--stop":
        stop()
        print("browser closed")
        return 0
    if argv[0] == "--broker":
        return broker()
    if argv[0] == "--engine":
        print(_engine())
        return 0
    if argv[0] == "-c" and len(argv) > 1:
        code = argv[1]
    elif argv[0] == "-f" and len(argv) > 1:
        code = open(argv[1]).read()
    else:
        code = " ".join(argv)
    ok, why = _permission("browser", code)
    if not ok:
        print(f"ERROR PermissionDenied: {why}", file=sys.stderr)
        return 3
    g = {k: v for k, v in globals().items() if not k.startswith("_")}
    try:
        exec(compile(code, "<browser>", "exec"), g)
    except Exception as e:
        print(f"ERROR {type(e).__name__}: {e}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
