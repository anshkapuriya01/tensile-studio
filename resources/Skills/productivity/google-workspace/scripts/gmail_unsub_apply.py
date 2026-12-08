"""Unsubscribe from every sender in senders.json (from gmail_unsub_scan.py).

Run: sh $GW/tensile_run.sh $GW/gmail_unsub_apply.py [--dry-run] [--keep a@x.com,b@y.com]
Order per sender: RFC 8058 one-click POST -> mailto (sent from the Gmail account) -> needs_browser.
Writes ~/.tensile/cache/scratch/unsub/results.json and appends to ~/.tensile/gmail_unsubscribed.json.
"""
import argparse, base64, json, os, re, ssl, sys, time, urllib.parse, urllib.request
from collections import Counter
from datetime import datetime
from email.mime.text import MIMEText
from pathlib import Path

HOME = Path(os.environ.get("TENSILE_HOME") or Path.home() / ".tensile")
sys.path.insert(0, str(HOME / "skills/productivity/google-workspace/scripts"))
from google_api import build_service  # noqa: E402

D = HOME / "cache/scratch/unsub"
UA = "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/129.0 Safari/537.36"

p = argparse.ArgumentParser()
p.add_argument("--dry-run", action="store_true")
p.add_argument("--keep", default="", help="comma-separated sender addresses never to unsubscribe (clients etc.)")
a = p.parse_args()
KEEP = {x.strip().lower() for x in a.keep.split(",") if x.strip()}

senders = json.loads((D / "senders.json").read_text())
svc = None if a.dry_run else build_service("gmail", "v1")
ctx = ssl.create_default_context()


def entries(h: str) -> list[str]:
    # header values can be folded across lines: strip ALL whitespace inside each <...>
    return [re.sub(r"\s+", "", x) for x in re.findall(r"<([^>]+)>", h or "")]


def one_click(url: str) -> tuple[bool, str]:
    req = urllib.request.Request(url, data=b"List-Unsubscribe=One-Click", method="POST", headers={
        "Content-Type": "application/x-www-form-urlencoded", "User-Agent": UA})
    try:
        with urllib.request.urlopen(req, timeout=25, context=ctx) as r:
            return 200 <= r.status < 300, f"POST {r.status}"
    except urllib.error.HTTPError as e:
        return False, f"POST HTTP {e.code}"
    except Exception as e:
        return False, f"POST error {type(e).__name__}: {str(e)[:120]}"


def mailto(uri: str) -> tuple[bool, str]:
    u = urllib.parse.urlparse(uri)
    to = urllib.parse.unquote(u.path)
    q = urllib.parse.parse_qs(u.query)
    subject = q.get("subject", ["unsubscribe"])[0] or "unsubscribe"
    body = q.get("body", ["unsubscribe"])[0] or "unsubscribe"
    if a.dry_run:
        return True, f"would mail {to} ({subject})"
    m = MIMEText(body, "plain", "utf-8")
    m["To"], m["Subject"] = to, subject
    try:
        res = svc.users().messages().send(userId="me", body={
            "raw": base64.urlsafe_b64encode(m.as_bytes()).decode()}).execute()
        return True, f"mailto {to} sent id={res['id']}"
    except Exception as e:
        return False, f"mailto error {str(e)[:120]}"


results = []
for s in senders:
    r = {"name": s.get("name", ""), "email": s["email"], "count": s["count"], "date": s.get("date", "")}
    lu = s.get("list_unsubscribe", "")
    if s["email"] in KEEP:
        r.update(status="kept", detail="on --keep list")
    elif not lu:
        r.update(status="no_header", detail="no List-Unsubscribe header", newest_id=s.get("newest_id"))
    else:
        es = entries(lu)
        https = [e for e in es if e.lower().startswith("http")]
        mails = [e for e in es if e.lower().startswith("mailto:")]
        tried, ok = [], False
        if https and "one-click" in s.get("one_click", "").lower():
            ok, msg = (True, f"would POST {https[0][:80]}") if a.dry_run else one_click(https[0])
            tried.append(msg)
        if not ok and mails:
            ok, msg = mailto(mails[0])
            tried.append(msg)
        if ok:
            r.update(status="unsubscribed", detail=" | ".join(tried))
        elif https:
            r.update(status="needs_browser", detail=" | ".join(tried) or "http link without one-click", url=https[0])
        else:
            r.update(status="failed", detail=" | ".join(tried))
        if not a.dry_run:
            time.sleep(0.4)
    results.append(r)
    print(f"{r['status']:13s} {r['email'][:45]:45s} {r['detail'][:90]}", flush=True)

(D / ("results_dry.json" if a.dry_run else "results.json")).write_text(json.dumps(results, indent=2, ensure_ascii=False))
if not a.dry_run:
    log = HOME / "gmail_unsubscribed.json"
    old = json.loads(log.read_text()) if log.exists() else []
    old.append({"at": datetime.now().isoformat(timespec="seconds"), "results": results})
    log.write_text(json.dumps(old, indent=2, ensure_ascii=False))
print(json.dumps(Counter(r["status"] for r in results)))
