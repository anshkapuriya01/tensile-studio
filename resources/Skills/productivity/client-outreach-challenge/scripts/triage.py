"""Fast parallel first-pass triage of candidate pages (stdlib, no browser).

Usage: python3 triage.py URL [URL ...]   (10 at a time in parallel, ~20s total)
Prints one JSON line per URL: status, title, published emails (mailto + text),
footer agency credits (Designed/Built/Powered/Website by ...), generator,
placeholder flags (Lorem / Click edit button / example.com / Sample Page ...),
and the last 260 chars of visible text. Use it to skip credit / no-email sites
before spending browser time; a flag here is NOT proof the filler is visible.
"""
import sys, re, ssl, json, urllib.request, html as H
from concurrent.futures import ThreadPoolExecutor

UA = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124 Safari/537.36"
ctx = ssl.create_default_context(); ctx.check_hostname = False; ctx.verify_mode = ssl.CERT_NONE

def fetch(u):
    try:
        r = urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent": UA}), timeout=20, context=ctx)
        return r.status, r.geturl(), r.read(3_000_000).decode('utf-8', 'replace')
    except urllib.error.HTTPError as e:
        try:
            return e.code, u, e.read().decode('utf-8', 'replace')
        except Exception:
            return e.code, u, ''
    except Exception as e:
        return 0, u, 'ERR ' + str(e)[:100]

def text(h):
    h = re.sub(r'(?is)<(script|style|noscript)[^>]*>.*?</\1>', ' ', h)
    t = re.sub(r'(?s)<[^>]+>', ' ', h)
    return re.sub(r'\s+', ' ', H.unescape(t)).strip()

def tri(u):
    if not u.startswith('http'):
        u = 'https://' + u
    st, fin, h = fetch(u)
    t = text(h)
    emails = sorted(set(e.lower() for e in re.findall(r'mailto:([^"\'?\s>]+)', h)) | set(e.lower() for e in re.findall(r'[\w.+-]+@[\w-]+(?:\.[\w-]+)+', t)))
    emails = [e for e in emails if not re.search(r'\.(png|jpg|webp|gif|svg)$', e) and 'sentry' not in e and 'wixpress' not in e][:8]
    credit = re.findall(r'(?i)((?:web)?(?:site)?\s*(?:designed|developed|built|created|made|powered|crafted|website|site|design|coded)\s+(?:with\s+\S+\s+)?by\s+[^|\u00a9.]{0,40})', t[-1500:])
    gen = re.findall(r'(?i)<meta[^>]+name=["\']generator["\'][^>]+content=["\']([^"\']+)', h)
    flags = [k for k in ['Lorem ipsum', 'Click edit button', 'I am text block', 'example.com', 'Sample Page', 'Hello world', '123 Fifth', 'A line about the service', 'Your Site Name', 'Just another WordPress site', 'Warning:', 'Deprecated:'] if k.lower() in (t + ' ' + h[:3000]).lower()]
    title = re.findall(r'(?is)<title[^>]*>(.*?)</title>', h)
    return {"u": u, "st": st, "final": fin, "title": H.unescape(title[0].strip())[:90] if title else '', "emails": emails, "credit": credit[:3], "gen": gen[:2], "flags": flags, "tail": t[-260:]}

# Hard wall-clock deadline: a site that drips bytes slowly can keep r.read()
# alive far past the 20s socket timeout, and a terminal call that runs ~7 min
# kills the whole cron session (lease lost). Print results as they finish,
# mark stragglers, and exit without waiting for hung threads.
import os
from concurrent.futures import as_completed, TimeoutError as FTE
DEADLINE = int(os.environ.get('TRIAGE_DEADLINE', '75'))
ex = ThreadPoolExecutor(10)
futs = {ex.submit(tri, u): u for u in sys.argv[1:]}
try:
    for f in as_completed(futs, timeout=DEADLINE):
        try:
            print(json.dumps(f.result(), ensure_ascii=False), flush=True)
        except Exception as e:
            print(json.dumps({"u": futs[f], "st": 0, "err": str(e)[:120]}), flush=True)
except FTE:
    for f, u in futs.items():
        if not f.done():
            print(json.dumps({"u": u, "st": 0, "err": f"triage deadline {DEADLINE}s"}), flush=True)
sys.stdout.flush()
os._exit(0)
