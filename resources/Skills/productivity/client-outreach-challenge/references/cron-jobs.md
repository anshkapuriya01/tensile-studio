# Outreach cron jobs (current setup since 2026-10-22)

Ansh's rules (22 Oct 2026): 20 first emails a day, sent one at a time with gaps,
new email style (see `email-playbook.md`), runs until he says stop, Telegram only
for leads and breakages.

## Checklist when (re)building the setup

1. `grep -c '^TELEGRAM_HOME_CHANNEL=' ~/.tensile/.env` must print 1. If 0, ask Ansh to
   send `/sethome` to the Tensile bot in the chat where he wants alerts.
2. `cronjob_manage action=list` and update existing `outreach-*` jobs instead of
   creating duplicates.
3. The two scripts the scheduler runs live in `~/.tensile/scripts/` and are copies of
   the skill's `scripts/outreach_sender.sh` and `scripts/outreach_inbox_gate.sh`.
   After editing either in the skill, `cp` it there again (`chmod +x`).

## Jobs

| name | schedule (IST) | kind | what it does |
|---|---|---|---|
| outreach-sender | `every 5m` | `no_agent=true`, `script=outreach_sender.sh` | `outreach_queue.py tick`: at most one email per tick, 7-13 min gaps, recipient 09:00-17:00, 10 first emails per region per local day + due follow-ups. Silent unless sending breaks. |
| outreach-research-eu | `0 11 * * *` | agent, skills client-outreach-challenge, google-workspace, humanizer, sales-fundamentals | tops the eu queue up to 12 (sending starts ~13:30 IST = 09:00 London BST, 14:30 IST in GMT), writes missing follow-ups, bounce sweep. `[SILENT]` unless the queue stays under 5 or Gmail is broken. |
| outreach-research-us | `30 16 * * *` | agent, same skills | same for us (sending starts 18:30 IST = 09:00 New York EDT, 19:30 IST in EST). |
| outreach-inbox | `every 30m` | agent, `script=outreach_inbox_gate.sh` | wakes only for new inbound mail in lead threads; Telegram only for interested/needs_human; Gmail failures alert after 3 failed checks, then every 6 h. |

All `deliver="telegram"`, repeat forever. Only outreach-inbox has
`attach_to_session=true` (Ansh may answer a hot-lead alert); the research jobs are silent.
`outreach-dm-list` stays paused (WhatsApp outreach stopped 17 Oct).

Research prompt (REGION = eu or us; eu = UK, Ireland, EU except DE/AT, Switzerland,
Nordics, UAE; us = USA and Canada):
```
You are running Ansh Kapuriya's cold-email outreach research for region REGION (...).
Follow the client-outreach-challenge skill exactly: its "Research run" section,
references/email-playbook.md (style from 22 Oct 2026: point out no faults, say the site
could look better and bring them more customers, unchanged $40 offer line, honest
curiosity subject that never poses as a customer), and its pitfalls.
Check today's date and time with `date` (IST).
1) Queue new REGION leads with `outreach_queue.py add` until region REGION has 12 pending
   (`outreach_queue.py status`). Every lead needs its first email, fu1 and fu2 written now,
   and the recipient's IANA time zone. Never email anyone yourself: the outreach-sender
   job mails the queue one at a time with gaps.
2) Write every follow-up body listed by `outreach_queue.py missing-fu` (any region) and
   store it with `add-fu`.
3) Run the skill's bounce sweep.
4) Final response: exactly [SILENT], unless region REGION ends this run with fewer than 5
   pending or Gmail is broken; then 2-3 plain lines saying what's wrong and why. Ansh wants
   Telegram messages only for leads and breakages.
Never ask questions (this is unattended). Never invent anything about a business.
```

Inbox prompt:
```
You are triaging replies for Ansh Kapuriya's cold-email outreach. The pre-run script
output above lists new inbound messages in lead threads (or a Gmail failure). Follow the
"Inbox triage" section of the client-outreach-challenge skill for every message: forward
interested/needs_human replies to Ansh (star in Gmail, no email to the client), send an
empathetic closing mail for polite declines, log opt-outs and bounces, and log every
message so it's not seen again.
Final response: the hot-lead alert(s) in the skill's format for interested/needs_human
replies ONLY, with a suggested reply. Everything else is handled silently, so answer
exactly [SILENT] when there is no lead. If the script output shows Gmail failing, follow
the skill's invalid_grant pitfall and send the short outage alert instead.
Never ask questions; when unsure, treat it as needs_human.
```

## When Ansh says stop

`python3 <skill>/scripts/outreach_queue.py stop` (instant, no email leaves after it),
then pause outreach-sender and both research jobs. Keep outreach-inbox running until
the last follow-up is 7+ days old, so late replies still reach him. Then send him
`leads.py stats` once.

## History

- 11-20 Oct 2026: "$100 in 10 days" challenge. Four agent runs a day each sent a
  burst of 5 fault-pointing emails (eu-1 13:30, eu-2 15:00, us-1 19:30, us-2 21:00, plus
  a 23:30 top-up) with a Telegram report per run. 107 first emails, 148 follow-ups,
  zero interested replies. Replaced on 22 Oct by the queue + spaced sender above.

## Portfolio notes

Reviewed 2026-10-12 (anshkapuriya.in, headline "Relax. Let AI do everything.",
AI systems builder):
- Pricing page: Website Redesign **$40** (modern layout for phone/tablet/desktop,
  refreshed typography/colour/imagery, faster loading + basic SEO, enquiry form
  to email, launch on existing domain). Also: resource-management web app $150,
  AI-powered app $200, offline custom software from $300.
- Best web proof point: **Chetna Industries website** (chetnaind.com), a
  responsive site for an ISO-certified brass manufacturer, reported
  **3x more customer enquiries**. Use it in fu2: "A site I rebuilt for a
  manufacturer tripled their enquiries." Don't inflate it.
- AI projects (useful when a reply asks about AI): AI customer support system (70%
  of common queries auto-resolved), news-scraping system (150+ sources, 15–16
  h/day research saved), n8n order management, offline AI folder organiser,
  Amplfyd (amplfyd.com).
- The portfolio's own CTA mailbox is contact@anshkapuriya.in, which is not the
  connected Gmail; Tensile can't see enquiries sent there.
- The FAQ says most projects take 15–20 business days. If a hot lead asks about
  timing, flag it to Ansh; a $40 redesign is probably much faster.
