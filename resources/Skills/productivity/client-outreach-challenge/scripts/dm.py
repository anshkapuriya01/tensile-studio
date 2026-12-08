#!/usr/bin/env python3
"""Second-channel list (WhatsApp / Instagram / Facebook) for Ansh's outreach leads.

Tensile can't send WhatsApp or Instagram messages. This builds a daily list of
tap-to-send links that Ansh sends himself from his phone. Stdlib only.

  dm.py candidates [--min-days 1] [--limit 10]
      Leads already emailed >= min-days ago, no real reply, not dropped, not yet
      listed. Scans each site (home + contact pages) for WhatsApp links, mobile
      numbers, Instagram and Facebook pages. Prints JSON.
  dm.py render PLAN.json [--mark]
      PLAN = [{"id": "L006", "channel": "whatsapp|instagram|facebook",
               "target": "971501234567 | handle | page", "text": "message"}]
      Prints the Telegram list (Markdown links). --mark records the leads in
      ~/.tensile/outreach/dm_log.json so they are never listed twice.
  dm.py log                      show what has been listed

Numbers are printed as digits only (no "+"), the format wa.me links need.
"""
import argparse
import concurrent.futures as cf
import json
import os
import re
import ssl
import sys
import urllib.parse
import urllib.request
from datetime import datetime, timedelta, timezone

HOME = os.environ.get("TENSILE_HOME", os.path.expanduser("~/.tensile"))
LEADS = os.path.join(HOME, "outreach", "leads.json")
LOG = os.path.join(HOME, "outreach", "dm_log.json")
IST = timezone(timedelta(hours=5, minutes=30))
UA = ("Mozilla/5.0 (iPhone; CPU iPhone OS 17_5 like Mac OS X) AppleWebKit/605.1.15 "
      "(KHTML, like Gecko) Version/17.5 Mobile/15E148 Safari/604.1")
CONTACT_PATHS = ["", "contact", "contact-us", "contact.html", "contact-us/", "about", "about-us"]
ELIGIBLE = {"contacted", "fu1_sent", "fu2_sent"}
JUNK_HANDLES = {"p", "reel", "reels", "explore", "accounts", "share", "sharer", "sharer.php", "tr",
                "plugins", "profile.php", "dialog", "codevz", "themerex", "wordpress", "elementor",
                "envato", "themeforest", "wix", "squarespace", "godaddy", "hibu", "instagram",
                "facebook", "pages", "groups", "watch", "events", "home.php", "login"}
STOP = {"the", "and", "ltd", "inc", "llc", "services", "service", "limited", "company", "group"}


def now():
    return datetime.now(IST)


def load(path, default):
    try:
        with open(path) as f:
            return json.load(f)
    except (OSError, ValueError):
        return default


def fetch(url):
    ctx = ssl.create_default_context()
    ctx.check_hostname = False
    ctx.verify_mode = ssl.CERT_NONE
    try:
        req = urllib.request.Request(url, headers={"User-Agent": UA})
        with urllib.request.urlopen(req, timeout=15, context=ctx) as r:
            return r.read(2_000_000).decode("utf-8", "replace")
    except Exception:
        return ""


def to_intl(raw, country):
    """Normalise a phone number to international digits, or None."""
    d = re.sub(r"\D", "", raw)
    if raw.strip().startswith("+"):
        return d
    if d.startswith("00"):
        return d[2:]
    c = (country or "").lower()
    if d.startswith("0"):
        if "uae" in c or "emirates" in c:
            return "971" + d[1:]
        if c in ("uk", "united kingdom", "england", "wales", "scotland"):
            return "44" + d[1:]
        if "ireland" in c:
            return "353" + d[1:]
    if c in ("usa", "us", "canada") and len(d) == 10:
        return "1" + d
    return d or None


def is_mobile(intl):
    """True when the number is a mobile (likely on WhatsApp)."""
    if not intl:
        return False
    return bool(re.fullmatch(r"9715\d{8}", intl) or re.fullmatch(r"447\d{9}", intl)
                or re.fullmatch(r"3538[3-9]\d{7}", intl))


def name_tokens(lead):
    words = re.findall(r"[a-z0-9]{4,}", (lead["business"] + " " + lead["domain"].split(".")[0]).lower())
    return {w for w in words if w not in STOP}


def channels(lead):
    base = lead["website"].rstrip("/") + "/"
    pages = [fetch(urllib.parse.urljoin(base, p)) for p in CONTACT_PATHS]
    html = "\n".join(pages)
    wa = set(re.findall(r"(?:wa\.me/|api\.whatsapp\.com/send/?\?phone=|whatsapp://send\?phone=)\+?(\d{8,15})", html))
    tels = {to_intl(t, lead["country"]) for t in re.findall(r'href=["\']tel:([^"\']+)', html)}
    tels |= {to_intl(t, lead["country"]) for t in re.findall(r"(\+?\d[\d\s().-]{8,16}\d)", re.sub(r"<[^>]+>", " ", html))}
    mobiles = {t for t in tels if is_mobile(t)}
    toks = name_tokens(lead)

    def own(handles):
        out = []
        for h in handles:
            hl = h.lower().strip("/")
            if hl in JUNK_HANDLES or hl.isdigit() and len(hl) < 6:
                continue
            if any(t in hl.replace(".", "").replace("_", "").replace("-", "") for t in toks):
                out.append(h.strip("/"))
        return sorted(set(out))

    ig = own(re.findall(r"instagram\.com/([A-Za-z0-9_.]{3,30})", html))
    fb = own(re.findall(r"facebook\.com/([A-Za-z0-9_.\-]{3,80})", html))
    return {"whatsapp": sorted(wa), "mobile": sorted(mobiles - wa), "instagram": ig, "facebook": fb}


def cmd_candidates(a):
    data = load(LEADS, {"leads": []})
    log = load(LOG, {})
    dnc = set(x.lower() for x in data.get("dnc", []))
    cutoff_day = now().date() - timedelta(days=a.min_days)
    pool = []
    for l in data["leads"]:
        if l["status"] not in ELIGIBLE or l["id"] in log:
            continue
        if l["email"].lower() in dnc or l["domain"].lower() in dnc:
            continue
        if [r for r in l["replies"] if r["classification"] != "auto_reply"]:
            continue
        init = l["emails"].get("initial")
        if not init or datetime.fromisoformat(init["sent_at"]).astimezone(IST).date() > cutoff_day:
            continue
        pool.append(l)
    with cf.ThreadPoolExecutor(8) as ex:
        found = list(ex.map(channels, pool))
    out = []
    for l, ch in zip(pool, found):
        if not (ch["whatsapp"] or ch["mobile"]):
            continue  # Ansh only sends WhatsApp (no Instagram/Facebook DMs)
        out.append({"id": l["id"], "business": l["business"], "country": l["country"],
                    "city": l.get("city", ""), "contact_name": l.get("contact_name", ""),
                    "website": l["website"], "issues": l["issues"],
                    "email_subject": l["emails"]["initial"].get("subject", ""),
                    "emailed": l["emails"]["initial"]["sent_at"][:10], "channels": ch})
    print(json.dumps(out[: a.limit], indent=1, ensure_ascii=False))


def link(item):
    text = urllib.parse.quote(item["text"])
    ch, tgt = item["channel"], item["target"].lstrip("+@")
    if ch == "whatsapp":
        digits = re.sub(r"\D", "", tgt)
        return f"https://wa.me/{digits}?text={text}"
    if ch == "instagram":
        return f"https://ig.me/m/{tgt}"
    if ch == "facebook":
        return f"https://m.me/{tgt}"
    raise SystemExit(f"unknown channel {ch}")


def cmd_render(a):
    plan = load(a.plan, None)
    if not plan:
        raise SystemExit("empty or unreadable plan")
    bad = [it["id"] for it in plan if it["channel"] != "whatsapp"]
    if bad:
        raise SystemExit(f"WhatsApp only (Ansh doesn't send Instagram/Facebook DMs): drop {bad}")
    data = load(LEADS, {"leads": []})
    leads = {l["id"]: l for l in data["leads"]}
    lines = []
    for i, it in enumerate(plan, 1):
        l = leads[it["id"]]
        url = link(it)
        if it["channel"] == "whatsapp":
            lines.append(f"{i}. {it['id']} {l['business']} ({l['country']}): "
                         f"[Open WhatsApp with the message ready]({url})")
        else:
            label = "Instagram DM" if it["channel"] == "instagram" else "Facebook Messenger"
            lines.append(f"{i}. {it['id']} {l['business']} ({l['country']}): [Open {label}]({url}), "
                         f"then paste:\n`{it['text']}`")
    print("\n\n".join(lines))
    if a.mark:
        log = load(LOG, {})
        for it in plan:
            log[it["id"]] = {"channel": it["channel"], "listed_at": now().isoformat(timespec="seconds")}
        os.makedirs(os.path.dirname(LOG), exist_ok=True)
        tmp = LOG + ".tmp"
        with open(tmp, "w") as f:
            json.dump(log, f, indent=1)
        os.replace(tmp, LOG)
        print(f"\n(marked {len(plan)} lead(s) as listed)", file=sys.stderr)


def main():
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    sub = p.add_subparsers(dest="cmd", required=True)
    s = sub.add_parser("candidates"); s.add_argument("--min-days", type=int, default=1,
                                                     help="emailed at least this many IST calendar days ago")
    s.add_argument("--limit", type=int, default=10); s.set_defaults(f=cmd_candidates)
    s = sub.add_parser("render"); s.add_argument("plan"); s.add_argument("--mark", action="store_true")
    s.set_defaults(f=cmd_render)
    s = sub.add_parser("log"); s.set_defaults(f=lambda a: print(json.dumps(load(LOG, {}), indent=1)))
    a = p.parse_args()
    a.f(a)


if __name__ == "__main__":
    main()
