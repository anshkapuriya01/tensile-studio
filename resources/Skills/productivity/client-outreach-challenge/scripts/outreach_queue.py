#!/usr/bin/env python3
"""Spaced send queue for Ansh's cold outreach (client-outreach-challenge skill).

Research runs (agent) find and check leads, write the first email plus both
follow-ups, and `add` them here. Nothing is emailed at that point. A no-agent cron
job runs `tick` every 5 minutes and sends at most ONE email per tick:

  * only inside the recipient's local working hours (09:00-17:00 in the lead's tz)
  * with a random 7-13 minute gap between any two sends (first emails and follow-ups)
  * first emails paced across each region's working day: 10 per region per local
    day (eu paced on London time, us on New York time) = 20 a day
  * follow-ups (leads.py due) fill the slots in between, oldest first, and are
    skipped while the lead's thread has an unlogged inbound message

`tick` prints nothing unless sending is broken; then it prints a short alert (the
cron job delivers it to Telegram), at most once every 6 hours.

Commands:
  add --business B --email E --website W --country C --region eu|us --tz Area/City
      --subject S --body-file F --fu1-file F --fu2-file F
      [--contact-name N] [--niche X] [--city Y] [--note "what could look better"]
  add-fu LEAD_ID --stage fu1|fu2 --body-file F --tz Area/City
  missing-fu                leads that will need a follow-up body that doesn't exist yet
  drop DOMAIN --reason R    remove a queued (not yet emailed) lead and skip the domain
  status                    queue depth, sent today per region, next send, errors
  tick [--dry-run] [--now ISO]
  stop | start              pause / resume all sending (creates/removes the STOP file)
"""
import argparse
import fcntl
import json
import math
import os
import random
import re
import subprocess
import sys
from datetime import datetime, timedelta
from pathlib import Path
from zoneinfo import ZoneInfo

IST = ZoneInfo("Asia/Kolkata")
HOME = Path(os.environ.get("TENSILE_HOME") or Path.home() / ".tensile")
OUT = Path(os.environ.get("OUTREACH_DIR") or HOME / "outreach")
Q = OUT / "queue"
FU = OUT / "followups"
TMP = OUT / "tmp"
STATE = OUT / "sender_state.json"
LOG = OUT / "sender.log"
STOP = OUT / "STOP"
LOCK = OUT / ".sender.lock"
LEADS = OUT / "leads.json"
S = Path(__file__).resolve().parent
GW = HOME / "skills/productivity/google-workspace/scripts"

REGION_TZ = {"eu": "Europe/London", "us": "America/New_York"}
PER_REGION = int(os.environ.get("OUTREACH_PER_REGION", "10"))
DAY_START, DAY_END = 9, 17          # recipient local hours
GAP_MIN, GAP_MAX = 7, 13            # minutes between any two sends
RETRY_AFTER_FAIL_MIN = 20
ALERT_AFTER_FAILS = 2
ALERT_EVERY_H = 6

SIG_LINES = ["Ansh Kapuriya", "Freelance AI Developer / Web Developer", "WhatsApp:",
             "Email: kapuriyaansh01@gmail.com", "Portfolio: anshkapuriya.in"]
BANNED_BODY = [
    "\u2014", "\u2013", "i came across", "hope this finds you", "hope you're well", "elevate", "seamless",
    "leverage", "game-changer", "game changer", "stunning", "next level", "online presence", "cutting-edge",
    "outdated", "dated", "old-fashioned", "ugly", "terrible", "awful", "cheapest", "ui/ux", "ui + ux", " ux ",
    " ui ", "seo", "responsive", "template", "plugin", "lorem", "html", " ssl", "unsubscribe",
    "won't follow up", "i won't email", "just checking in", "bumping this", "quick nudge",
]
BANNED_SUBJECT = [
    "re:", "fw:", "fwd:", "$", "!", "free", "urgent", "act now", "guarantee", "quote", "inquiry", "enquiry",
    "request", "order", "invoice", "appointment", "reservation", "payment", "refund", "complaint",
    "booking for", "your booking", "are you available", "available on", "do you do", "can you do",
    "price for", "how much", "\u2014", "\u2013",
]
SUFFIXES = re.compile(r"\b(ltd|llc|inc|co|limited|corp|company|plc)\.?$", re.I)


# ---------------------------------------------------------------- helpers
def now_ist() -> datetime:
    return datetime.now(IST)


def iso(dt: datetime) -> str:
    return dt.isoformat(timespec="seconds")


def run(cmd: list, env_extra: dict | None = None) -> tuple[int, str]:
    env = dict(os.environ, PATH=f"{Path.home()}/.local/bin:" + os.environ.get("PATH", "/usr/bin:/bin"))
    env.update(env_extra or {})
    p = subprocess.run([str(c) for c in cmd], capture_output=True, text=True, env=env)
    return p.returncode, (p.stdout + (("\n" + p.stderr) if p.stderr.strip() else "")).strip()


def leads_cmd(*args) -> tuple[int, str]:
    return run([sys.executable, S / "leads.py", *args])


def mailer(*args, dry: bool = False) -> tuple[int, str]:
    return run(["sh", GW / "tensile_run.sh", S / "mailer.py", *args],
               {"OUTREACH_DRY_RUN": "1"} if dry else None)


def first_json(text: str):
    start = min([i for i in (text.find("{"), text.find("[")) if i >= 0], default=-1)
    if start < 0:
        return None
    try:
        return json.JSONDecoder().raw_decode(text[start:])[0]
    except ValueError:
        return None


def domain_of(value: str) -> str:
    value = value.strip().lower()
    if "@" in value and "/" not in value:
        return value.split("@", 1)[1]
    value = re.sub(r"^[a-z]+://", "", value).split("/")[0].split(":")[0]
    return value[4:] if value.startswith("www.") else value


def log(event: str, **kw) -> None:
    OUT.mkdir(parents=True, exist_ok=True)
    with open(LOG, "a") as f:
        f.write(json.dumps({"at": iso(now_ist()), "event": event, **kw}, ensure_ascii=False) + "\n")


def load_state() -> dict:
    try:
        return json.loads(STATE.read_text())
    except (OSError, ValueError):
        return {}


def save_state(st: dict) -> None:
    tmp = STATE.with_suffix(".tmp")
    tmp.write_text(json.dumps(st, indent=2))
    os.replace(tmp, STATE)


def load_leads() -> dict:
    try:
        return json.loads(LEADS.read_text())
    except (OSError, ValueError):
        return {"leads": []}


def pending(region: str) -> list[Path]:
    d = Q / region
    return sorted(d.glob("*.json")) if d.exists() else []


def words_before_signature(body: str) -> int:
    return len(body.split("\nAnsh Kapuriya\n")[0].split())


def valid_tz(tz: str) -> bool:
    try:
        ZoneInfo(tz)
        return "/" in tz
    except Exception:
        return False


def hits(text: str, banned: list[str]) -> list[str]:
    """Banned entries found in text; entries starting/ending with a letter match whole words only
    (so 'dated' doesn't fire on 'updated' and 'free' doesn't fire on 'freelance')."""
    found = []
    for b in banned:
        b = b.strip()
        pat = (r"\b" if b[0].isalnum() else "") + re.escape(b) + (r"\b" if b[-1].isalnum() else "")
        if re.search(pat, text, re.I):
            found.append(b)
    return found


def core_name(business: str) -> str:
    name = re.sub(r"\(.*?\)", "", business).strip().rstrip(",. ")
    name = SUFFIXES.sub("", name).strip().rstrip(",. ")
    return name.lower()


# ---------------------------------------------------------------- gates
def check_subject(subject: str) -> list[str]:
    errs = []
    n = len(subject.split())
    if not 2 <= n <= 8:
        errs.append(f"subject has {n} words (2-8)")
    errs += [f"subject contains banned '{b}'" for b in hits(subject, BANNED_SUBJECT)]
    if any(len(w) > 4 and w.isupper() for w in re.findall(r"[A-Za-z]+", subject)):
        errs.append("subject has an ALL-CAPS word")
    if ">" in subject:
        errs.append("subject contains '>'")
    return errs


def check_common(body: str, label: str) -> list[str]:
    errs = [f"{label}: banned '{b}'" for b in hits(body, BANNED_BODY)]
    if ">" in body:
        errs.append(f"{label}: contains '>'")
    if "$40" not in body:
        errs.append(f"{label}: no $40 offer")
    return errs


def check_initial(subject: str, body: str, business: str, city: str) -> list[str]:
    errs = check_subject(subject) + check_common(body, "first email")
    lines = [l.strip() for l in body.strip().splitlines()]
    tail = lines[-len(SIG_LINES):]
    if len(tail) < len(SIG_LINES) or any(not t.startswith(s) for t, s in zip(tail, SIG_LINES)) \
            or "8320357793" not in tail[2]:
        errs.append("first email: must end with Ansh's exact signature")
    w = words_before_signature(body)
    if not 35 <= w <= 50:
        errs.append(f"first email: {w} words before the signature (35-50)")
    pre = body.split("\nAnsh Kapuriya\n")[0].lower()
    for must in ("3 rounds", "goes live", "owe nothing"):
        if must not in pre:
            errs.append(f"first email: offer line must keep '{must}'")
    if pre.replace("like it?", "").count("?") > 1:
        errs.append("first email: more than one question")
    text = (subject + " " + pre).lower()
    cn, c = core_name(business), (city or "").split(",")[0].split("(")[0].split("/")[0].strip().lower()
    if not ((cn and cn in text) or (c and c in text)):
        errs.append("first email: name the business or its town at least once (personal detail)")
    return errs


def check_fu(body: str, stage: str) -> list[str]:
    errs = check_common(body, stage)
    w = len(body.split())
    if not 20 <= w <= 55:
        errs.append(f"{stage}: {w} words (20-55)")
    if body.strip().splitlines()[-1].strip() != "Ansh":
        errs.append(f"{stage}: must end with the sign-off 'Ansh' on its own line")
    return errs


# ---------------------------------------------------------------- commands
def queued_conflict(dom: str, email: str) -> str | None:
    for region in REGION_TZ:
        for p in pending(region):
            it = json.loads(p.read_text())
            if it["domain"] == dom or it["email"].lower() == email.lower():
                return f"already queued ({p.name})"
    return None


def cmd_add(a):
    body, fu1, fu2 = (Path(f).read_text().strip() + "\n" for f in (a.body_file, a.fu1_file, a.fu2_file))
    errs = check_initial(a.subject, body, a.business, a.city or "") + check_fu(fu1, "fu1") + check_fu(fu2, "fu2")
    if not valid_tz(a.tz):
        errs.append(f"bad --tz {a.tz} (use an IANA name like Europe/London)")
    dom = domain_of(a.website)
    rc, chk = leads_cmd("check", a.website, "--email", a.email)
    if rc != 0 or not chk.startswith("NEW"):
        errs.append(f"leads.py check: {chk}")
    conflict = queued_conflict(dom, a.email)
    if conflict:
        errs.append(conflict)
    if errs:
        print("REJECTED:\n- " + "\n- ".join(errs))
        sys.exit(1)
    (Q / a.region).mkdir(parents=True, exist_ok=True)
    item = {
        "business": a.business, "email": a.email.strip(), "website": a.website, "domain": dom,
        "country": a.country, "region": a.region, "niche": a.niche or "", "city": a.city or "",
        "contact_name": a.contact_name or "", "tz": a.tz, "note": a.note or "",
        "subject": a.subject, "body": body, "fu1": fu1, "fu2": fu2, "queued_at": iso(now_ist()),
    }
    path = Q / a.region / f"{now_ist():%Y%m%d%H%M%S}_{dom}.json"
    path.write_text(json.dumps(item, indent=2, ensure_ascii=False))
    log("queued", region=a.region, domain=dom, subject=a.subject)
    print(f"QUEUED {path.name} ({len(pending(a.region))} pending in {a.region}, "
          f"{words_before_signature(body)} words)")


def cmd_add_fu(a):
    body = Path(a.body_file).read_text().strip() + "\n"
    errs = check_fu(body, a.stage)
    if not valid_tz(a.tz):
        errs.append(f"bad --tz {a.tz}")
    data = load_leads()
    lead = next((l for l in data["leads"] if l["id"].lower() == a.lead_id.lower()), None)
    if not lead:
        errs.append(f"no lead {a.lead_id}")
    if errs:
        print("REJECTED:\n- " + "\n- ".join(errs))
        sys.exit(1)
    FU.mkdir(parents=True, exist_ok=True)
    p = FU / f"{lead['id']}.json"
    fu = json.loads(p.read_text()) if p.exists() else {"id": lead["id"], "business": lead["business"]}
    fu[a.stage] = body
    fu["tz"] = a.tz
    p.write_text(json.dumps(fu, indent=2, ensure_ascii=False))
    print(f"OK {lead['id']} {a.stage} stored ({len(body.split())} words)")


def next_stage(lead: dict) -> str | None:
    if any(r["classification"] != "auto_reply" for r in lead.get("replies", [])):
        return None
    return {"contacted": "fu1", "fu1_sent": "fu2"}.get(lead["status"])


def cmd_missing_fu(a):
    miss = []
    for lead in load_leads()["leads"]:
        st = next_stage(lead)
        if not st:
            continue
        p = FU / f"{lead['id']}.json"
        fu = json.loads(p.read_text()) if p.exists() else {}
        need = [s for s in ("fu1", "fu2") if (s == "fu2" or st == "fu1") and not fu.get(s)]
        if need or not fu.get("tz"):
            miss.append({"id": lead["id"], "business": lead["business"], "contact_name": lead["contact_name"],
                         "city": lead["city"], "country": lead["country"], "niche": lead["niche"],
                         "status": lead["status"], "missing": need + ([] if fu.get("tz") else ["tz"])})
    print(json.dumps(miss, indent=2, ensure_ascii=False))


def cmd_drop(a):
    dom, n = domain_of(a.domain), 0
    for region in REGION_TZ:
        for p in pending(region):
            if json.loads(p.read_text())["domain"] == dom:
                (Q / "dropped").mkdir(parents=True, exist_ok=True)
                p.rename(Q / "dropped" / p.name)
                n += 1
    leads_cmd("skip", dom, "--reason", a.reason)
    log("dropped", domain=dom, reason=a.reason)
    print(f"OK dropped {n} queued item(s) for {dom}")


def region_day_count(data: dict, region: str, now: datetime) -> int:
    tz = ZoneInfo(REGION_TZ[region])
    today = now.astimezone(tz).date()
    return sum(1 for l in data["leads"] if l["region"] == region and "initial" in l["emails"]
               and datetime.fromisoformat(l["emails"]["initial"]["sent_at"]).astimezone(tz).date() == today)


def allowance(region: str, now: datetime) -> int:
    local = now.astimezone(ZoneInfo(REGION_TZ[region]))
    start = local.replace(hour=DAY_START, minute=0, second=0, microsecond=0)
    if local < start:
        return 0
    frac = min(1.0, (local - start) / timedelta(hours=DAY_END - DAY_START))
    return min(PER_REGION, max(1, math.ceil(PER_REGION * frac)))


def in_hours(now: datetime, tz: str) -> bool:
    return DAY_START <= now.astimezone(ZoneInfo(tz)).hour < DAY_END


def cmd_status(a):
    now = now_ist()
    data, st = load_leads(), load_state()
    rows = {}
    for r in REGION_TZ:
        rows[r] = {"pending": len(pending(r)), "sent_today_local": region_day_count(data, r, now),
                   "paced_allowance_now": allowance(r, now),
                   "local_time": now.astimezone(ZoneInfo(REGION_TZ[r])).strftime("%a %H:%M")}
    due = []
    for r in REGION_TZ:
        rc, outp = leads_cmd("due", "--region", r)
        for d in first_json(outp) or []:
            fu = FU / f"{d['id']}.json"
            fj = json.loads(fu.read_text()) if fu.exists() else {}
            due.append(f"{d['id']} {d['stage']} body={'yes' if fj.get(d['stage']) else 'MISSING'}")
    print(json.dumps({"now_ist": iso(now), "stopped": STOP.exists(), "regions": rows,
                      "followups_due_now": due, "state": st}, indent=2))


# ---------------------------------------------------------------- tick (sender)
def write_tmp(text: str) -> Path:
    TMP.mkdir(parents=True, exist_ok=True)
    p = TMP / f"body_{os.getpid()}_{random.randint(0, 1 << 30)}.txt"
    p.write_text(text)
    return p


def send_initial(path: Path, dry: bool) -> tuple[str, str]:
    """Returns (result, detail): result in sent|dropped|failed|dry."""
    it = json.loads(path.read_text())
    errs = check_initial(it["subject"], it["body"], it["business"], it["city"])
    if errs:
        return _drop(path, "gate: " + "; ".join(errs))
    lead_id = it.get("lead_id")
    if not lead_id:
        rc, chk = leads_cmd("check", it["website"], "--email", it["email"])
        if rc != 0 or not chk.startswith("NEW"):
            return _drop(path, chk)
    body_file = write_tmp(it["body"])
    try:
        if dry:
            rc, outp = mailer("send", "--to", it["email"], "--subject", it["subject"], "--body-file", body_file, dry=True)
            return "dry", f"initial {it['region']} {it['business']} <{it['email']}> | {it['subject']} | rc={rc}"
        if not lead_id:
            rc, outp = leads_cmd("add", "--business", it["business"], "--email", it["email"], "--website",
                                 it["website"], "--country", it["country"], "--region", it["region"], "--niche",
                                 it["niche"], "--city", it["city"], "--contact-name", it["contact_name"],
                                 "--issues", it.get("note", ""))
            m = re.search(r"L\d{3,}", outp)
            if rc != 0 or not m:
                return _drop(path, f"leads.py add failed: {outp[:200]}")
            lead_id = m.group(0)
            it["lead_id"] = lead_id
            path.write_text(json.dumps(it, indent=2, ensure_ascii=False))
        rc, outp = mailer("send", "--to", it["email"], "--subject", it["subject"], "--body-file", body_file)
        res = first_json(outp) or {}
        if rc != 0 or not res.get("id"):
            leads_cmd("set", lead_id, "status=send_failed", f"notes=send failed, will retry: {outp[-150:]}")
            return "failed", outp
        leads_cmd("sent", lead_id, "--stage", "initial", "--message-id", res["id"], "--thread-id",
                  res.get("threadId", ""), "--subject", it["subject"])
        FU.mkdir(parents=True, exist_ok=True)
        (FU / f"{lead_id}.json").write_text(json.dumps(
            {"id": lead_id, "business": it["business"], "tz": it["tz"], "fu1": it["fu1"], "fu2": it["fu2"]},
            indent=2, ensure_ascii=False))
        (Q / "sent").mkdir(parents=True, exist_ok=True)
        path.rename(Q / "sent" / f"{lead_id}.json")
        log("sent", stage="initial", id=lead_id, business=it["business"], to=it["email"], subject=it["subject"])
        return "sent", lead_id
    finally:
        body_file.unlink(missing_ok=True)


def _drop(path: Path, reason: str) -> tuple[str, str]:
    (Q / "dropped").mkdir(parents=True, exist_ok=True)
    path.rename(Q / "dropped" / path.name)
    log("dropped", item=path.name, reason=reason[:300])
    return "dropped", reason


def send_followup(d: dict, fu: dict, lead: dict, dry: bool) -> tuple[str, str]:
    stage = d["stage"]
    if lead.get("thread_id"):
        rc, outp = mailer("thread-inbound", "--thread-id", lead["thread_id"])
        found = first_json(outp)
        if rc != 0 or found is None:
            return "failed", outp
        if found:
            log("fu_held", id=d["id"], stage=stage, reason="unlogged inbound message in thread")
            return "held", "reply waiting for triage"
    body_file = write_tmp(fu[stage])
    try:
        rc, outp = mailer("followup", "--sent-id", d["initial_message_id"], "--to", d["email"],
                          "--body-file", body_file, dry=dry)
        if dry:
            return "dry", f"{stage} {d['id']} {d['business']} <{d['email']}> rc={rc}"
        res = first_json(outp) or {}
        if rc != 0 or not res.get("id"):
            return "failed", outp
        leads_cmd("sent", d["id"], "--stage", stage, "--message-id", res["id"], "--thread-id", res.get("threadId", ""))
        log("sent", stage=stage, id=d["id"], business=d["business"], to=d["email"])
        return "sent", d["id"]
    finally:
        body_file.unlink(missing_ok=True)


def failure_alert(st: dict, detail: str, now: datetime) -> str | None:
    st["fail_count"] = st.get("fail_count", 0) + 1
    st.setdefault("failing_since", iso(now))
    st["last_error"] = detail[-400:]
    st["next_send_at"] = iso(now + timedelta(minutes=RETRY_AFTER_FAIL_MIN))
    log("send_failed", count=st["fail_count"], error=detail[-400:])
    last = st.get("last_alert_at")
    if st["fail_count"] < ALERT_AFTER_FAILS or (
            last and now - datetime.fromisoformat(last) < timedelta(hours=ALERT_EVERY_H)):
        return None
    st["last_alert_at"] = iso(now)
    token = any(x in detail for x in ("invalid_grant", "expired or revoked", "Token has been expired"))
    since = datetime.fromisoformat(st["failing_since"]).strftime("%d %b %H:%M")
    lines = [f"\u26a0\ufe0f Outreach emails are not going out ({st['fail_count']} failed tries since {since} IST)."]
    if token:
        lines.append("Cause: the Gmail sign-in expired. Open Tensile and say \"reconnect Gmail\".")
    else:
        lines.append("Error: " + " ".join(detail.split())[-250:])
    lines.append("Nothing is lost: queued emails go out once it's fixed. Next reminder in 6 hours if it's still broken.")
    return "\n".join(lines)


def cmd_tick(a):
    if STOP.exists():
        return
    OUT.mkdir(parents=True, exist_ok=True)
    lock = open(LOCK, "a+")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except BlockingIOError:
        return
    now = datetime.fromisoformat(a.now).astimezone(IST) if a.now else now_ist()
    st = load_state()
    if not a.dry_run and st.get("next_send_at") and now < datetime.fromisoformat(st["next_send_at"]):
        return
    data = load_leads()
    by_id = {l["id"]: l for l in data["leads"]}

    # 1) first emails, paced per region
    behind = []
    for r in REGION_TZ:
        sent, allow = region_day_count(data, r, now), allowance(r, now)
        if sent < allow:
            items = [p for p in pending(r) if in_hours(now, json.loads(p.read_text())["tz"])]
            if items:
                behind.append((allow - sent, r, items))
    result, detail = None, ""
    for _, r, items in sorted(behind, key=lambda x: -x[0]):
        for p in items[:5]:
            result, detail = send_initial(p, a.dry_run)
            if result != "dropped":
                break
        if result in ("sent", "failed", "dry"):
            break

    # 2) follow-ups, oldest first
    if result not in ("sent", "failed", "dry"):
        due = []
        for r in REGION_TZ:
            rc, outp = leads_cmd("due", "--region", r)
            due += first_json(outp) or []
        due.sort(key=lambda d: by_id[d["id"]]["emails"]["initial"]["sent_at"])
        for d in due:
            fp = FU / f"{d['id']}.json"
            fu = json.loads(fp.read_text()) if fp.exists() else {}
            if not fu.get(d["stage"]) or not fu.get("tz") or not in_hours(now, fu["tz"]):
                continue
            result, detail = send_followup(d, fu, by_id[d["id"]], a.dry_run)
            if result in ("sent", "failed", "dry"):
                break

    if a.dry_run:
        print(f"[dry-run {iso(now)}] {result or 'nothing to send'}: {detail}")
        return
    if result == "sent":
        st.update(fail_count=0, last_error="", next_send_at=iso(now + timedelta(
            minutes=random.uniform(GAP_MIN, GAP_MAX))), last_sent_at=iso(now))
        st.pop("failing_since", None)
        st.pop("last_alert_at", None)
        save_state(st)
    elif result == "failed":
        alert = failure_alert(st, detail, now)
        save_state(st)
        if alert:
            print(alert)


def cmd_stop(a):
    STOP.write_text(iso(now_ist()))
    print("STOPPED: no emails will be sent until `start`")


def cmd_start(a):
    STOP.unlink(missing_ok=True)
    print("STARTED")


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("add")
    for f in ("--business", "--email", "--website", "--country", "--tz", "--subject",
              "--body-file", "--fu1-file", "--fu2-file"):
        s.add_argument(f, required=True)
    s.add_argument("--region", required=True, choices=list(REGION_TZ))
    for f in ("--contact-name", "--niche", "--city", "--note"):
        s.add_argument(f)
    s.set_defaults(f=cmd_add)
    s = sub.add_parser("add-fu"); s.add_argument("lead_id"); s.add_argument("--stage", required=True, choices=["fu1", "fu2"])
    s.add_argument("--body-file", required=True); s.add_argument("--tz", required=True); s.set_defaults(f=cmd_add_fu)
    s = sub.add_parser("missing-fu"); s.set_defaults(f=cmd_missing_fu)
    s = sub.add_parser("drop"); s.add_argument("domain"); s.add_argument("--reason", required=True); s.set_defaults(f=cmd_drop)
    s = sub.add_parser("status"); s.set_defaults(f=cmd_status)
    s = sub.add_parser("tick"); s.add_argument("--dry-run", action="store_true"); s.add_argument("--now")
    s.set_defaults(f=cmd_tick)
    s = sub.add_parser("stop"); s.set_defaults(f=cmd_stop)
    s = sub.add_parser("start"); s.set_defaults(f=cmd_start)
    a = p.parse_args()
    a.f(a)


if __name__ == "__main__":
    main()
