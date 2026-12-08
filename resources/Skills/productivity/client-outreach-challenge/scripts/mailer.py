#!/usr/bin/env python3
"""Gmail helper for the outreach challenge (proper threading + reply detection).

Run ONLY through the google-workspace runner so the Google libs import:
  GW=$HOME/.tensile/skills/productivity/google-workspace/scripts
  MAIL="sh $GW/tensile_run.sh $HOME/.tensile/skills/productivity/client-outreach-challenge/scripts/mailer.py"

Commands (JSON out):
  $MAIL send --to EMAIL --subject S --body-file F        first-touch email (plain text)
  $MAIL followup --sent-id GMAIL_ID --to EMAIL --body-file F
        threaded follow-up to OUR earlier message (google_api `gmail reply` would
        address it to ourselves, because it replies to the From header)
  $MAIL reply --message-id THEIR_GMAIL_ID --body-file F   threaded reply to THEIR message
  $MAIL new-replies [--days 3]   unprocessed inbound messages in watched lead threads
  $MAIL star MESSAGE_ID          add STARRED + IMPORTANT (used for hot leads)
--body "text" works instead of --body-file for any send command.
Set OUTREACH_DRY_RUN=1 to print the composed message instead of sending it.
"""
import argparse
import base64
import json
import os
import sys
from email.mime.text import MIMEText
from email.utils import parseaddr
from pathlib import Path

HOME = Path(os.environ.get("TENSILE_HOME") or Path.home() / ".tensile")
GW = HOME / "skills" / "productivity" / "google-workspace" / "scripts"
sys.path.insert(0, str(GW))
from google_api import build_service  # noqa: E402

DATA = Path(os.environ.get("OUTREACH_DIR") or HOME / "outreach") / "leads.json"


def body_text(a) -> str:
    if a.body_file:
        return Path(a.body_file).expanduser().read_text(encoding="utf-8").strip() + "\n"
    if a.body:
        return a.body.strip() + "\n"
    sys.exit("ERROR: --body or --body-file required")


def headers(msg: dict) -> dict:
    return {h["name"].lower(): h["value"] for h in msg.get("payload", {}).get("headers", [])}


def rfc_id(svc, gmail_id: str) -> tuple[dict, dict]:
    msg = svc.users().messages().get(
        userId="me", id=gmail_id, format="metadata",
        metadataHeaders=["From", "To", "Reply-To", "Subject", "Message-ID", "References"],
    ).execute()
    return msg, headers(msg)


def send_raw(svc, to: str, subject: str, text: str, thread_id: str | None = None,
             in_reply_to: str | None = None, references: str | None = None) -> dict:
    m = MIMEText(text, "plain", "utf-8")
    m["To"] = to
    m["Subject"] = subject
    if in_reply_to:
        m["In-Reply-To"] = in_reply_to
        m["References"] = (references + " " + in_reply_to).strip() if references else in_reply_to
    if os.environ.get("OUTREACH_DRY_RUN"):
        return {"status": "dry_run", "to": to, "subject": subject, "threadId": thread_id or "",
                "in_reply_to": m["In-Reply-To"] or "", "references": m["References"] or "", "body": text}
    body = {"raw": base64.urlsafe_b64encode(m.as_bytes()).decode()}
    if thread_id:
        body["threadId"] = thread_id
    res = svc.users().messages().send(userId="me", body=body).execute()
    return {"status": "sent", "id": res["id"], "threadId": res.get("threadId", ""), "to": to, "subject": subject}


def re_subject(subject: str) -> str:
    return subject if subject.lower().startswith("re:") else f"Re: {subject}"


def cmd_send(a, svc):
    print(json.dumps(send_raw(svc, a.to, a.subject, body_text(a)), indent=2))


def cmd_followup(a, svc):
    msg, h = rfc_id(svc, a.sent_id)
    res = send_raw(svc, a.to, re_subject(h.get("subject", "")), body_text(a), msg["threadId"],
                   h.get("message-id"), h.get("references"))
    print(json.dumps(res, indent=2))


def cmd_reply(a, svc):
    msg, h = rfc_id(svc, a.message_id)
    to = h.get("reply-to") or h.get("from", "")
    res = send_raw(svc, to, re_subject(h.get("subject", "")), body_text(a), msg["threadId"],
                   h.get("message-id"), h.get("references"))
    print(json.dumps(res, indent=2))


def cmd_new_replies(a, svc):
    data = json.loads(DATA.read_text()) if DATA.exists() else {"leads": [], "processed_message_ids": []}
    watched = {"contacted", "fu1_sent", "fu2_sent", "interested", "needs_human", "declined"}
    threads = {l["thread_id"]: l["id"] for l in data["leads"] if l.get("thread_id") and l["status"] in watched}
    processed = set(data.get("processed_message_ids", []))
    if not threads:
        print("[]")
        return
    me = svc.users().getProfile(userId="me").execute()["emailAddress"].lower()
    recent, token = set(), None
    while True:
        resp = svc.users().threads().list(userId="me", q=f"newer_than:{a.days}d -from:me",
                                          maxResults=200, pageToken=token).execute()
        recent.update(t["id"] for t in resp.get("threads", []))
        token = resp.get("nextPageToken")
        if not token or len(recent) > 1000:
            break
    found = []
    for tid in sorted(recent & set(threads)):
        th = svc.users().threads().get(userId="me", id=tid, format="metadata",
                                       metadataHeaders=["From", "Subject", "Date"]).execute()
        for m in th.get("messages", []):
            h = headers(m)
            sender = parseaddr(h.get("from", ""))[1].lower()
            if m["id"] in processed or sender == me or "SENT" in m.get("labelIds", []):
                continue
            found.append({
                "lead_id": threads[tid], "message_id": m["id"], "thread_id": tid,
                "from": h.get("from", ""), "subject": h.get("subject", ""), "date": h.get("date", ""),
                "snippet": m.get("snippet", ""),
                "looks_like_bounce": any(x in sender for x in ("mailer-daemon", "postmaster")),
            })
    print(json.dumps(found, indent=2, ensure_ascii=False))


def cmd_thread_inbound(a, svc):
    """Unprocessed inbound messages in ONE thread (cheap pre-follow-up check)."""
    data = json.loads(DATA.read_text()) if DATA.exists() else {"processed_message_ids": []}
    processed = set(data.get("processed_message_ids", []))
    me = svc.users().getProfile(userId="me").execute()["emailAddress"].lower()
    th = svc.users().threads().get(userId="me", id=a.thread_id, format="metadata",
                                   metadataHeaders=["From"]).execute()
    found = []
    for m in th.get("messages", []):
        sender = parseaddr(headers(m).get("from", ""))[1].lower()
        if m["id"] in processed or sender == me or "SENT" in m.get("labelIds", []):
            continue
        found.append({"message_id": m["id"], "from": sender})
    print(json.dumps(found))


def cmd_star(a, svc):
    res = svc.users().messages().modify(userId="me", id=a.message_id,
                                        body={"addLabelIds": ["STARRED", "IMPORTANT"]}).execute()
    print(json.dumps({"id": res["id"], "labels": res.get("labelIds", [])}))


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)

    def with_body(s):
        s.add_argument("--body"); s.add_argument("--body-file")

    s = sub.add_parser("send"); s.add_argument("--to", required=True); s.add_argument("--subject", required=True)
    with_body(s); s.set_defaults(f=cmd_send)
    s = sub.add_parser("followup"); s.add_argument("--sent-id", required=True); s.add_argument("--to", required=True)
    with_body(s); s.set_defaults(f=cmd_followup)
    s = sub.add_parser("reply"); s.add_argument("--message-id", required=True); with_body(s); s.set_defaults(f=cmd_reply)
    s = sub.add_parser("new-replies"); s.add_argument("--days", type=int, default=3); s.set_defaults(f=cmd_new_replies)
    s = sub.add_parser("star"); s.add_argument("message_id"); s.set_defaults(f=cmd_star)
    s = sub.add_parser("thread-inbound"); s.add_argument("--thread-id", required=True)
    s.set_defaults(f=cmd_thread_inbound)
    a = p.parse_args()
    a.f(a, build_service("gmail", "v1"))


if __name__ == "__main__":
    main()
