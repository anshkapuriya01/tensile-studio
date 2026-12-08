"""For senders apply couldn't finish (no_header / needs_browser / failed): pull unsubscribe links
from the newest message body.

Run: sh $GW/tensile_run.sh $GW/gmail_unsub_links.py  -> ~/.tensile/cache/scratch/unsub/leftovers.json
"""
import base64, html, json, os, re, sys
from pathlib import Path

HOME = Path(os.environ.get("TENSILE_HOME") or Path.home() / ".tensile")
sys.path.insert(0, str(HOME / "skills/productivity/google-workspace/scripts"))
from google_api import build_service  # noqa: E402

D = HOME / "cache/scratch/unsub"
senders = {s["email"]: s for s in json.loads((D / "senders.json").read_text())}
results = json.loads((D / "results.json").read_text())
svc = build_service("gmail", "v1")
KW = re.compile(r"unsubscribe|opt[\s-]?out|email preferences|manage (your )?(email|notification|subscription)s?|"
                r"notification settings|stop receiving|email settings|preferences", re.I)


def parts(p):
    yield p
    for c in p.get("parts", []) or []:
        yield from parts(c)


out = []
for r in results:
    if r["status"] not in ("no_header", "needs_browser", "failed"):
        continue
    s = senders[r["email"]]
    msg = svc.users().messages().get(userId="me", id=s["newest_id"], format="full").execute()
    htmls, texts = [], []
    for p in parts(msg["payload"]):
        data = p.get("body", {}).get("data")
        if not data:
            continue
        t = base64.urlsafe_b64decode(data + "==").decode("utf-8", "replace")
        (htmls if p.get("mimeType") == "text/html" else texts).append(t)
    links = []
    for h in htmls:
        # labelled anchors, plus the "To Unsubscribe <a>Click here</a>" pattern
        for href, inner in re.findall(r'<a\b[^>]*href=["\']([^"\']+)["\'][^>]*>(.*?)</a>', h, re.I | re.S):
            label = re.sub(r"<[^>]+>|\s+", " ", inner).strip()
            href = html.unescape(href).strip()
            if href.startswith("http") and (KW.search(label) or KW.search(href)):
                links.append({"label": label[:60], "url": href})
        for m in re.finditer(r'(?i)(unsubscribe|opt.?out)[^<]{0,40}<a\b[^>]*href=["\']([^"\']+)', h):
            links.append({"label": m.group(1), "url": html.unescape(m.group(2)).strip()})
    for t in texts:
        for m in re.finditer(r"(?i)(unsubscribe|opt.?out|preferences)[^\n]{0,80}?(https?://\S+)", t):
            links.append({"label": m.group(1), "url": m.group(2).rstrip(").,>")})
    seen, uniq = set(), []
    for l in links:
        if l["url"] not in seen:
            seen.add(l["url"])
            uniq.append(l)
    out.append({"email": r["email"], "name": r["name"], "status": r["status"], "count": r["count"],
                "header_url": re.sub(r"\s+", "", r.get("url", "")), "body_links": uniq[:4],
                "subject": s.get("subject", "")})
    print(f"{r['status']:13s} {r['email'][:42]:42s} links={len(uniq)} "
          f"{(uniq[0]['label'] + ' ' + uniq[0]['url'][:70]) if uniq else ''}")
(D / "leftovers.json").write_text(json.dumps(out, indent=2, ensure_ascii=False))
