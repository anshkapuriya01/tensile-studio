"""Scan Gmail (default: Promotions) into one row per sender with its newest List-Unsubscribe headers.

Run: sh $GW/tensile_run.sh $GW/gmail_unsub_scan.py [--query Q] [--max N]
Writes ~/.tensile/cache/scratch/unsub/senders.json and prints a JSON summary.
Batches of 20 metadata gets with per-id retry: batches of 50 get most items rejected with 429.
"""
import argparse, json, os, sys, time
from email.utils import parseaddr, parsedate_to_datetime
from pathlib import Path

HOME = Path(os.environ.get("TENSILE_HOME") or Path.home() / ".tensile")
sys.path.insert(0, str(HOME / "skills/productivity/google-workspace/scripts"))
from google_api import build_service  # noqa: E402

OUT = HOME / "cache/scratch/unsub"
OUT.mkdir(parents=True, exist_ok=True)

p = argparse.ArgumentParser()
p.add_argument("--query", default="category:promotions")
p.add_argument("--max", type=int, default=5000)
a = p.parse_args()

svc = build_service("gmail", "v1")
ids, token = [], None
while len(ids) < a.max:
    r = svc.users().messages().list(userId="me", q=a.query, maxResults=500, pageToken=token,
                                    includeSpamTrash=False).execute()
    ids += [m["id"] for m in r.get("messages", [])]
    token = r.get("nextPageToken")
    if not token:
        break
ids = ids[: a.max]
print(f"messages matching '{a.query}': {len(ids)}", file=sys.stderr)

rows = {}
failed = []
WANT = ["From", "Subject", "Date", "List-Unsubscribe", "List-Unsubscribe-Post", "List-Id"]


def cb(rid, resp, exc):
    if exc is not None:
        failed.append(rid)
        return
    h = {x["name"].lower(): x["value"] for x in resp.get("payload", {}).get("headers", [])}
    name, addr = parseaddr(h.get("from", ""))
    addr = addr.lower()
    try:
        ts = parsedate_to_datetime(h.get("date")).timestamp()
    except Exception:
        ts = int(resp.get("internalDate", "0")) / 1000
    r = rows.setdefault(addr, {"email": addr, "name": name, "count": 0, "newest_ts": 0})
    r["count"] += 1
    if ts > r["newest_ts"]:
        r.update(newest_ts=ts, newest_id=resp["id"], subject=h.get("subject", ""), date=h.get("date", ""),
                 list_unsubscribe=h.get("list-unsubscribe", ""), one_click=h.get("list-unsubscribe-post", ""),
                 list_id=h.get("list-id", ""), name=name or r["name"])


todo, size = list(ids), 20
for attempt in range(8):
    failed.clear()
    for i in range(0, len(todo), size):
        batch = svc.new_batch_http_request(callback=cb)
        for mid in todo[i:i + size]:
            batch.add(svc.users().messages().get(userId="me", id=mid, format="metadata", metadataHeaders=WANT),
                      request_id=mid)
        batch.execute()
        time.sleep(0.5)
    print(f"pass {attempt + 1}: {len(todo)} tried, {len(failed)} failed", file=sys.stderr)
    if not failed:
        break
    todo, size = list(failed), max(5, size // 2)
    time.sleep(5)

senders = sorted(rows.values(), key=lambda r: -r["newest_ts"])
(OUT / "senders.json").write_text(json.dumps(senders, indent=2, ensure_ascii=False))
print(json.dumps({"messages": len(ids), "senders": len(senders), "errors": len(failed),
                  "with_unsub_header": sum(1 for s in senders if s.get("list_unsubscribe")),
                  "one_click": sum(1 for s in senders if "one-click" in s.get("one_click", "").lower())}))
