#!/usr/bin/env python3
"""Lead tracker for Ansh's international client-outreach challenge.

Stdlib only. Data lives in $TENSILE_HOME/outreach/leads.json (default ~/.tensile).
All times are IST (UTC+05:30). Every mutating command takes an exclusive file lock
so the cron jobs (outreach runs + 2-hourly inbox watch) never clobber each other.

Commands (all print JSON or a one-line status):
  check DOMAIN_OR_URL [--email E]     NEW / DUPLICATE (exit 1 if duplicate, DNC, or skipped)
  skip DOMAIN --reason R              remember an audited-but-unsuitable site
  unskip DOMAIN                       undo a mistaken skip (does not touch DNC)
  add --business B --email E --website W --country C --region us|eu
      [--contact-name N] [--niche X] [--city Y] [--issues "a|b"]   -> lead id
  quota                               initial emails sent today (IST) vs daily cap
  sent ID --stage initial|fu1|fu2|closing --message-id M --thread-id T [--subject S]
  due --region us|eu                  leads due a follow-up now
  active-threads                      {thread_id: lead_id} for threads still watched
  reply ID --message-id M --classification C [--summary S]
      C in: interested, needs_human, declined, opted_out, bounced, auto_reply, other
  processed MESSAGE_ID                mark an inbox message handled without a lead update
  is-processed MESSAGE_ID             exit 0 if processed, 1 if not
  set ID key=value [key=value ...]    edit simple fields (status, notes, contact_name, ...)
  dnc EMAIL_OR_DOMAIN                 add to do-not-contact list
  show ID | list [--status S] | stats
"""
import argparse
import fcntl
import json
import os
import sys
from contextlib import contextmanager
from datetime import datetime, timedelta, timezone
from pathlib import Path
from urllib.parse import urlparse

IST = timezone(timedelta(hours=5, minutes=30))
DAILY_CAP = int(os.environ.get("OUTREACH_DAILY_CAP", "20"))
FU1_AFTER_DAYS = 2
FU2_AFTER_DAYS = 5
MIN_FU_GAP_DAYS = 2  # fu2 never lands within 2 days of fu1 (catch-up after an outage)
HOME = Path(os.environ.get("TENSILE_HOME") or Path.home() / ".tensile")
DATA_DIR = Path(os.environ.get("OUTREACH_DIR") or HOME / "outreach")
DATA = DATA_DIR / "leads.json"
LOCK = DATA_DIR / ".leads.lock"
WATCHED = {"contacted", "fu1_sent", "fu2_sent", "no_followup", "interested", "needs_human", "declined"}
STATUS_FOR = {
    "interested": "interested",
    "needs_human": "needs_human",
    "declined": "declined",  # becomes declined_closed once the closing mail is logged
    "opted_out": "opted_out",
    "bounced": "bounced",
}


def now() -> datetime:
    return datetime.now(IST)


def iso(dt: datetime) -> str:
    return dt.isoformat(timespec="seconds")


def parse(ts: str) -> datetime:
    return datetime.fromisoformat(ts)


def domain_of(value: str) -> str:
    value = value.strip().lower()
    if "@" in value and "/" not in value:
        return value.split("@", 1)[1]
    if "://" not in value:
        value = "http://" + value
    host = urlparse(value).hostname or ""
    return host[4:] if host.startswith("www.") else host


def empty() -> dict:
    return {"leads": [], "dnc": [], "processed_message_ids": [], "skipped": {}}


@contextmanager
def store(write: bool):
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    with open(LOCK, "a+") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX if write else fcntl.LOCK_SH)
        data = json.loads(DATA.read_text()) if DATA.exists() else empty()
        for k, v in empty().items():
            data.setdefault(k, v)
        yield data
        if write:
            tmp = DATA.with_suffix(".tmp")
            tmp.write_text(json.dumps(data, indent=2, ensure_ascii=False))
            os.replace(tmp, DATA)


def find(data: dict, lead_id: str) -> dict:
    for lead in data["leads"]:
        if lead["id"].lower() == lead_id.lower():
            return lead
    sys.exit(f"ERROR: no lead {lead_id}")


def out(obj) -> None:
    print(json.dumps(obj, indent=2, ensure_ascii=False))


def duplicate_reason(data: dict, dom: str, email: str | None) -> str | None:
    email = (email or "").strip().lower()
    edom = domain_of(email) if email else ""
    for entry in data["dnc"]:
        if entry in (dom, email) or (edom and entry == edom):
            return f"on do-not-contact list ({entry})"
    if dom in data["skipped"]:
        return f"already audited and skipped: {data['skipped'][dom]}"
    for lead in data["leads"]:
        if lead["domain"] == dom:
            return f"already a lead ({lead['id']}, {lead['status']})"
        if email and lead["email"].lower() == email:
            return f"email already used by {lead['id']}"
    return None


def cmd_check(a):
    with store(False) as data:
        reason = duplicate_reason(data, domain_of(a.target), a.email)
    if reason:
        print(f"DUPLICATE: {reason}")
        sys.exit(1)
    print("NEW")


def cmd_skip(a):
    with store(True) as data:
        data["skipped"][domain_of(a.domain)] = f"{a.reason} ({now():%Y-%m-%d})"
    print(f"OK: skipped {domain_of(a.domain)}")


def cmd_unskip(a):
    """Undo a skip recorded by mistake (DNC entries are never touched)."""
    dom = domain_of(a.domain)
    with store(True) as data:
        old = data["skipped"].pop(dom, None)
    print(f"OK: unskipped {dom} (was: {old})" if old else f"NOT SKIPPED: {dom}")


def cmd_add(a):
    dom = domain_of(a.website)
    with store(True) as data:
        reason = duplicate_reason(data, dom, a.email)
        if reason:
            sys.exit(f"ERROR: not added, {reason}")
        lead_id = f"L{len(data['leads']) + 1:03d}"
        data["leads"].append({
            "id": lead_id,
            "business": a.business,
            "contact_name": a.contact_name or "",
            "email": a.email.strip(),
            "website": a.website,
            "domain": dom,
            "country": a.country,
            "region": a.region,
            "niche": a.niche or "",
            "city": a.city or "",
            "issues": [s.strip() for s in (a.issues or "").split("|") if s.strip()],
            "created_at": iso(now()),
            "status": "drafted",
            "emails": {},
            "replies": [],
            "notes": "",
        })
    print(lead_id)


def sent_today(data: dict) -> int:
    today = now().date()
    return sum(
        1 for lead in data["leads"]
        if "initial" in lead["emails"] and parse(lead["emails"]["initial"]["sent_at"]).astimezone(IST).date() == today
    )


def cmd_quota(a):
    with store(False) as data:
        n = sent_today(data)
    out({"date_ist": str(now().date()), "sent_today": n, "cap": DAILY_CAP, "remaining": max(0, DAILY_CAP - n)})


def cmd_sent(a):
    with store(True) as data:
        lead = find(data, a.id)
        if a.stage == "initial" and "initial" not in lead["emails"] and sent_today(data) >= DAILY_CAP:
            print(f"WARNING: daily cap {DAILY_CAP} already reached; logging anyway because the mail was sent")
        lead["emails"][a.stage] = {
            "sent_at": iso(now()), "message_id": a.message_id, "thread_id": a.thread_id, "subject": a.subject or "",
        }
        if a.stage == "initial":
            lead["thread_id"] = a.thread_id
            lead["status"] = "contacted"
        elif a.stage == "fu1":
            lead["status"] = "fu1_sent"
        elif a.stage == "fu2":
            lead["status"] = "fu2_sent"
        elif a.stage == "closing":
            lead["status"] = "declined_closed"
            dom = lead["domain"]
            if dom not in data["dnc"]:
                data["dnc"].append(dom)
    print(f"OK: {a.id} {a.stage} logged, status={lead['status']}")


def cmd_due(a):
    t = now()
    due = []
    with store(False) as data:
        for lead in data["leads"]:
            if lead["region"] != a.region:
                continue
            real_replies = [r for r in lead["replies"] if r["classification"] not in ("auto_reply",)]
            if real_replies or "initial" not in lead["emails"]:
                continue
            first = parse(lead["emails"]["initial"]["sent_at"])
            if lead["status"] == "contacted" and t - first >= timedelta(days=FU1_AFTER_DAYS):
                stage = "fu1"
            elif (lead["status"] == "fu1_sent" and t - first >= timedelta(days=FU2_AFTER_DAYS)
                  and ("fu1" not in lead["emails"]
                       or t - parse(lead["emails"]["fu1"]["sent_at"]) >= timedelta(days=MIN_FU_GAP_DAYS))):
                stage = "fu2"
            else:
                continue
            due.append({
                "id": lead["id"], "stage": stage, "business": lead["business"],
                "contact_name": lead["contact_name"], "email": lead["email"],
                "website": lead["website"], "issues": lead["issues"],
                "initial_message_id": lead["emails"]["initial"]["message_id"],
                "initial_subject": lead["emails"]["initial"].get("subject", ""),
            })
    out(due)


def cmd_active_threads(a):
    with store(False) as data:
        threads = {lead["thread_id"]: lead["id"] for lead in data["leads"]
                   if lead.get("thread_id") and lead["status"] in WATCHED}
        out({"threads": threads, "processed_message_ids": data["processed_message_ids"][-2000:]})


def cmd_reply(a):
    with store(True) as data:
        lead = find(data, a.id)
        lead["replies"].append({
            "message_id": a.message_id, "at": iso(now()),
            "classification": a.classification, "summary": a.summary or "",
        })
        if a.classification in STATUS_FOR:
            lead["status"] = STATUS_FOR[a.classification]
        if a.classification in ("opted_out", "bounced"):
            for entry in (lead["domain"], lead["email"].lower()):
                if entry not in data["dnc"]:
                    data["dnc"].append(entry)
        if a.message_id not in data["processed_message_ids"]:
            data["processed_message_ids"].append(a.message_id)
    print(f"OK: {a.id} reply logged as {a.classification}, status={lead['status']}")


def cmd_processed(a):
    with store(True) as data:
        if a.message_id not in data["processed_message_ids"]:
            data["processed_message_ids"].append(a.message_id)
    print("OK")


def cmd_is_processed(a):
    with store(False) as data:
        hit = a.message_id in data["processed_message_ids"]
    print("YES" if hit else "NO")
    sys.exit(0 if hit else 1)


def cmd_set(a):
    allowed = {"status", "notes", "contact_name", "email", "country", "region", "niche", "city", "business"}
    with store(True) as data:
        lead = find(data, a.id)
        for pair in a.pairs:
            key, _, value = pair.partition("=")
            if key not in allowed:
                sys.exit(f"ERROR: cannot set {key}; allowed: {sorted(allowed)}")
            lead[key] = value
    print(f"OK: {a.id} updated")


def cmd_dnc(a):
    entry = a.entry.strip().lower()
    with store(True) as data:
        if entry not in data["dnc"]:
            data["dnc"].append(entry)
    print(f"OK: {entry} on do-not-contact list")


def cmd_show(a):
    with store(False) as data:
        out(find(data, a.id))


def cmd_list(a):
    with store(False) as data:
        rows = [
            {k: lead[k] for k in ("id", "business", "country", "email", "website", "status")}
            for lead in data["leads"] if not a.status or lead["status"] == a.status
        ]
    out(rows)


def cmd_stats(a):
    with store(False) as data:
        by_status = {}
        for lead in data["leads"]:
            by_status[lead["status"]] = by_status.get(lead["status"], 0) + 1
        out({
            "date_ist": str(now().date()),
            "total_leads": len(data["leads"]),
            "initial_sent_today": sent_today(data),
            "initial_sent_total": sum(1 for l in data["leads"] if "initial" in l["emails"]),
            "followups_sent_total": sum(1 for l in data["leads"] for s in ("fu1", "fu2") if s in l["emails"]),
            "by_status": by_status,
            "skipped_sites": len(data["skipped"]),
            "dnc": len(data["dnc"]),
        })


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("check"); s.add_argument("target"); s.add_argument("--email"); s.set_defaults(f=cmd_check)
    s = sub.add_parser("skip"); s.add_argument("domain"); s.add_argument("--reason", required=True); s.set_defaults(f=cmd_skip)
    s = sub.add_parser("unskip"); s.add_argument("domain"); s.set_defaults(f=cmd_unskip)
    s = sub.add_parser("add")
    for flag in ("--business", "--email", "--website", "--country"):
        s.add_argument(flag, required=True)
    s.add_argument("--region", required=True, choices=["us", "eu"])
    for flag in ("--contact-name", "--niche", "--city", "--issues"):
        s.add_argument(flag)
    s.set_defaults(f=cmd_add)
    s = sub.add_parser("quota"); s.set_defaults(f=cmd_quota)
    s = sub.add_parser("sent"); s.add_argument("id")
    s.add_argument("--stage", required=True, choices=["initial", "fu1", "fu2", "closing"])
    s.add_argument("--message-id", required=True); s.add_argument("--thread-id", required=True); s.add_argument("--subject")
    s.set_defaults(f=cmd_sent)
    s = sub.add_parser("due"); s.add_argument("--region", required=True, choices=["us", "eu"]); s.set_defaults(f=cmd_due)
    s = sub.add_parser("active-threads"); s.set_defaults(f=cmd_active_threads)
    s = sub.add_parser("reply"); s.add_argument("id"); s.add_argument("--message-id", required=True)
    s.add_argument("--classification", required=True,
                   choices=["interested", "needs_human", "declined", "opted_out", "bounced", "auto_reply", "other"])
    s.add_argument("--summary"); s.set_defaults(f=cmd_reply)
    s = sub.add_parser("processed"); s.add_argument("message_id"); s.set_defaults(f=cmd_processed)
    s = sub.add_parser("is-processed"); s.add_argument("message_id"); s.set_defaults(f=cmd_is_processed)
    s = sub.add_parser("set"); s.add_argument("id"); s.add_argument("pairs", nargs="+"); s.set_defaults(f=cmd_set)
    s = sub.add_parser("dnc"); s.add_argument("entry"); s.set_defaults(f=cmd_dnc)
    s = sub.add_parser("show"); s.add_argument("id"); s.set_defaults(f=cmd_show)
    s = sub.add_parser("list"); s.add_argument("--status"); s.set_defaults(f=cmd_list)
    s = sub.add_parser("stats"); s.set_defaults(f=cmd_stats)
    a = p.parse_args()
    a.f(a)


if __name__ == "__main__":
    main()
