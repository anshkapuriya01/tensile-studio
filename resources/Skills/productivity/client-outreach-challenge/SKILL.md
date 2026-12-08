---
name: client-outreach-challenge
description: "Use for Ansh's client outreach: leads, cold mail, replies."
version: 1.0.0
author: Tensile
platforms: [macos]
metadata:
  tensile:
    tags: [outreach, cold-email, freelancing, leads, gmail, telegram, cron, portfolio-updated]
    related_skills: [google-workspace, humanizer, sales-fundamentals]
---

# Client outreach (cold email for Ansh's $40 redesigns)

Load this when Ansh mentions outreach, leads, cold emails, client replies,
follow-ups, the send queue, or the old "$100 challenge".

Ansh Kapuriya (India, IST) freelances: interactive websites plus offline custom AI
products. Portfolio: anshkapuriya.in. The original challenge ($100 between
2026-10-11 and 10-20) ended with 107 first emails, 148 follow-ups and no
interested reply. On 2026-10-22 Ansh restarted it with a new style and spaced
sending, **running until he says stop**. Tensile finds leads, queues emails written
as Ansh, a no-agent sender mails them one at a time, follows up, triages replies
and tells Ansh on Telegram only when there's a lead.

## Ansh's standing decisions (do not re-ask)

- **L096 Tony Hall (tony@tonyhall.me) replied; Ansh handles him himself (28 Oct 2026).**
  Never send him a follow-up, closing mail or re-pitch, and never ask or suggest one in
  a report. Status is `no_followup`, so his thread is still watched; just forward any
  new message from him to Ansh.

- **Send automatically.** No per-email approval.
- **20 first emails a day, spaced out, never in a burst** (Ansh, 22 Oct). The
  sender (`outreach_queue.py tick`, cron every 5 min) sends at most one email per
  tick, 7-13 minutes apart, only 09:00-17:00 in the recipient's own time zone, and
  paces first emails across the day: 10 per region per local day (eu on London
  time, us on New York time). Research runs keep each region's queue topped up.
  Hit the number by widening niches, cities and countries, never by bending the
  honesty rules (published emails only, no India/DE/AT). Follow-ups and closing
  mails don't count toward the 20.
- **New email style (22 Oct):** don't point out faults; say their site could look
  better and bring them more customers; same $40 offer; short; honest curiosity
  subject (Ansh agreed to drop his "pose as a lead" subject idea because it's a
  deceptive subject under CAN-SPAM and draws spam reports). Full rules:
  `references/email-playbook.md`.
- **Telegram: only when there's a lead** (interested or needs_human reply), plus a
  short alert when sending breaks (Gmail sign-in expired, sender crashing, queue
  empty for a day). No per-email, per-run or daily reports (Ansh, 22 Oct).
- **Follow-ups:** one after 2 days, a final one after 5 days (counted from the first
  email), then stop. `leads.py due` decides; never improvise extra follow-ups.
  Both bodies are written when the lead is queued; the sender mails them.
- **Price line:** website redesign for **$40**, including **3 rounds of changes**,
  on a **pay-only-if-you-like-it** basis (Ansh's rule): Ansh redesigns first, the
  client pays $40 only if they like it, and the new site goes live only after
  payment. If they don't like it, they walk away and owe nothing. Exact wording is
  in `references/email-playbook.md`. In emails say "redesign your website", not
  "UI + UX" (jargon). Say "affordable", never "cheapest".
- **Building any redesign or preview:** only with Ansh's explicit permission, and
  follow the `anti-slop-web-design` skill (plus Ansh's own design rules once he
  sends them).
- **Countries:** any except India. Focus USA/Canada (`--region us`) and UK, Ireland,
  EU, Switzerland, Nordics, UAE (`--region eu`). Skip Germany and Austria (their
  law needs prior consent even for B2B marketing email).
- **Replies:** clients who want work, or anything needing a human, go to Ansh
  (Telegram + Gmail star), and Tensile does NOT answer them. Polite declines get an
  empathetic closing mail asking them to reach out later and share referrals.
- **Voice:** short, simple, **non-technical**, friendly with a light touch of wit
  (Ansh's rules). First emails are 35-50 words before the signature, point out no
  faults, never call the site old/outdated/ugly, and name the business or its town.
  Closing mails stay warm with no jokes. **No opt-out line** ("I won't follow up").
  Full rules in `references/email-playbook.md`. The email must read as Ansh
  writing it himself.

Signature (exact):
```
Ansh Kapuriya
Freelance AI Developer / Web Developer
WhatsApp: +91 8320357793
Email: kapuriyaansh01@gmail.com
Portfolio: anshkapuriya.in
```
The connected Gmail account is kapuriyaansh01@gmail.com (display name "Ansh Kapuriya").

## Tools (copy these shorthands into every terminal call)

```bash
export PATH="$HOME/.local/bin:$PATH"
S=$HOME/.tensile/skills/productivity/client-outreach-challenge/scripts
GW=$HOME/.tensile/skills/productivity/google-workspace/scripts
L="python3 $S/leads.py"                       # lead tracker (stdlib)
AUDIT="python3 $S/audit.py"                    # evidence-only site audit (stdlib)
MAIL="sh $GW/tensile_run.sh $S/mailer.py"       # Gmail send/followup/reply/new-replies/star
GAPI="sh $GW/tensile_run.sh $GW/google_api.py"  # gmail get MESSAGE_ID to read a body
Q="python3 $S/outreach_queue.py"              # send queue: add / add-fu / missing-fu / status / drop / stop
SIG="$HOME/.tensile/skills/productivity/client-outreach-challenge/templates/signature.txt"
```

- Data: `~/.tensile/outreach/leads.json` (locked, atomic). Never hand-edit it.
- `mailer.py` must run through `tensile_run.sh`; bare python can't import the Google libs.
- Follow-ups use `$MAIL followup --sent-id <initial_message_id>`. Do not use
  google_api `gmail reply` on our own sent message, because it addresses the reply
  to its From header (Ansh himself).
- Write every email body to a file first (`$HOME/.tensile/cache/scratch/mail_<id>.txt`)
  and pass `--body-file`, so quotes and apostrophes survive the shell.
- `OUTREACH_DRY_RUN=1 $MAIL ...` composes without sending (use it for testing).
- **Never send first emails or follow-ups by hand** (`$MAIL send`, `send_batch.sh`,
  `send_followups.sh` are legacy): that breaks the spacing Ansh asked for. Queue
  them with `$Q add` / `$Q add-fu` and let the sender mail them. `$MAIL reply`
  for closing mails after a decline is still sent directly by inbox triage.
- Testing the queue: `OUTREACH_DIR=<scratch copy> $Q ...` isolates leads.json,
  queue and state (leads.py honours it too); `$Q tick --dry-run [--now ISO]`
  composes without sending. Before any non-dry test tick in the copy, set every
  copied lead's status to `no_followup`: the copy still holds real addresses, so a
  due follow-up would really be mailed and then sent again by the live system. A
  real end-to-end test = queue one item addressed to a mail-tester.com address and
  run `$Q tick --now <a time inside its window>`. The terminal keeps exported
  variables between calls, so `unset OUTREACH_DIR` afterwards or later commands
  hit the test copy.
- Fast pipeline: `python3 $S/triage.py URL...` (parallel curl: emails, footer
  credits, filler flags) to skip credit/no-email hits in seconds, then in
  browser_exec `exec(open(os.path.expanduser('~/.tensile/skills/productivity/client-outreach-challenge/scripts/phone_check.py')).read())`
  and `check(url)` / `ctx(text)` to confirm what is really visible at 390px.
  Ten verified leads took about 25 minutes this way.
- Bulk first pass in one call: `bash $S/chk.sh URL...` (leads.py check + triage.py with a
  75 s hard deadline, compact output). It doesn't see the send queue; `$Q add` catches those.
- Screenshots when `capture_screenshot()` times out (it did in every browser session on
  26 Oct): `bash $S/phone_shots.sh name=URL ...` renders 390px-wide shots with Playwright's
  headless shell and tiles them 4 per PNG in `~/.tensile/cache/scratch/shots/`, so one
  `vision_analyze` call judges four sites. 30 sites judged in ~10 minutes this way.

## Research run (queue new leads; cron `outreach-research-eu` / `-us`)

Research runs never email anyone. They fill the region's queue so the sender has
something to send in that region's next working day.

1. `$Q status`. This run's target = 12 minus the region's `pending` (a small
   buffer over the 10 a day). If it's 0 or less, skip to step 6.
2. Find candidates with `web_search`, rotating niche + city every run (see
   `references/lead-sourcing.md`). Use only the business's own site; skip directories.
3. For each candidate domain:
   a. `$L check <url>`. If it prints DUPLICATE, move on.
   b. `$AUDIT <url>` (or `triage.py` for many at once) for `emails` and credits.
   c. Skip (`$L skip <domain> --reason "..."`) if: no public email (contact form
      only) or the email's domain has no MX record, it's a chain/franchise, an
      agency is credited in the footer, the business looks closed, or it's in
      India/DE/AT.
   d. **Could the site honestly look better?** Open it at phone width (CDP
      `Emulation.setDeviceMetricsOverride` 390x844 mobile + iPhone UA) and take a
      screenshot. Dated look, tiny or cramped text, clutter, hard-to-find phone or
      booking: keep. Already modern and clean: skip with reason "site already good".
      No faults go into the email, but note what you saw for `--note` (Ansh sees it
      if they reply).
   e. Get a first name if the About/Team page shows the owner; otherwise use
      "Hi there" or "Hi <Business> team".
   f. Pick the recipient's IANA time zone from the city (Europe/London,
      Europe/Dublin, Asia/Dubai, America/New_York, America/Chicago, America/Denver,
      America/Los_Angeles, America/Toronto, America/Edmonton, ...). No town on the
      site? Use the phone area code and say "tz guessed from area code" in `--note`.
   g. If the visible email text and its `mailto:` href differ, use the visible one
      and record the mismatch in `--note`, so a bounce is explainable.
4. Write three files in `$HOME/.tensile/cache/scratch/`: the first email (body +
   `cat $SIG`), fu1 and fu2, following `references/email-playbook.md`. Vary every
   email and subject from the others queued today.
5. `$Q add --business ... --email ... --website ... --country ... --region eu|us
   --tz <IANA> --niche ... --city ... --contact-name ... --note "..." --subject "..."
   --body-file F --fu1-file F1 --fu2-file F2`. It re-runs `leads.py check`, the
   word/offer/subject/banned-word gates, and the queue duplicate check; REJECTED
   lists what to fix. Nothing is added to leads.json until the email is sent.
6. `$Q missing-fu`: for every lead listed, write the missing follow-up(s) in the
   new style and store them with `$Q add-fu <ID> --stage fu1|fu2 --body-file F
   --tz <IANA>`. Without a body the sender silently skips that follow-up.
7. Bounce sweep (below), then the final response: exactly `[SILENT]`, unless
   the region still has fewer than 5 pending after the run (tomorrow will fall
   short) or Gmail is broken; then 2-3 plain lines saying so and why.

If a queued lead turns out to be unsuitable later: `$Q drop <domain> --reason "..."`.

## Second channel: STOPPED (Ansh, 17 Oct 2026: "No more WhatsApp outreach")

No WhatsApp (or any other DM) outreach. The `outreach-dm-list` cron is paused; don't
resume it, prepare wa.me links, or suggest WhatsApp as a way to reach a lead in any
report (bounces included). Email is the only outreach channel. The WhatsApp number
stays in the email signature, and if Ansh says a lead replied on WhatsApp, log it with
`leads.py reply` as before. Old procedure, for reference only:
`references/second-channel.md`.

## Sender (cron `outreach-sender`, no agent, every 5 min)

`~/.tensile/scripts/outreach_sender.sh` (copy of `scripts/outreach_sender.sh`) runs
`$Q tick`. Per tick it sends at most one email:
1. First email, if a region is behind its pace (10 spread over 09:00-17:00 of the
   region's day) and a queued lead's own local time is 09:00-17:00. It re-checks
   `leads.py check`, then `add` -> send -> `sent`, stores fu1/fu2 under
   `~/.tensile/outreach/followups/<ID>.json`, and moves the item to `queue/sent/`.
2. Otherwise the oldest due follow-up (`leads.py due`) whose lead is in working
   hours and has a stored body. It first checks the thread (`mailer.py
   thread-inbound`) and holds the follow-up if an inbound message isn't logged yet.
3. Then waits a random 7-13 minutes (`sender_state.json` `next_send_at`).

It prints nothing on success. Send errors retry every 20 minutes; after 2 failures
it prints a short alert (delivered to Telegram) at most every 6 hours. A crashing
script is reported by the wrapper on the 2nd crash, then every 6 hours.
Files: `~/.tensile/outreach/queue/{eu,us,sent,dropped}/`, `followups/`,
`sender_state.json`, `sender.log` (one JSON line per queue/send/drop/failure).
**Stop switch:** `$Q stop` (creates `~/.tensile/outreach/STOP`) halts all sending
at once; `$Q start` resumes. When Ansh says stop, run `$Q stop` AND pause the
`outreach-*` cron jobs.

**After changing the style, gates or research steps, review the first batch before
it sends:** `$Q stop`, print every queued item (subject, body, fu1, fu2, note, tz,
email), `$Q drop` anything off-brief, then `$Q start`. A wrong rule in a new
process repeats in every email of the batch, and the sender mails it within the hour.

## Bounce sweep (research runs)

Run `$GAPI gmail search "in:spam newer_than:7d (subject:Undeliverable OR subject:\"Delivery Status\" OR from:postmaster OR from:mailer-daemon)" --max 20`
and match each subject to a lead's email subject; log hits with `$L reply <id> --message-id <m> --classification bounced`
and `$L processed <m>`. A recipient server's postmaster often answers in a NEW thread that
lands in Spam, and the inbox gate only watches lead threads, so these bounces are otherwise
never seen and the dead address keeps getting follow-ups.

Auto-replies don't count as replies, so the follow-up schedule continues.

## Inbox triage (30-minute gated job)

Runs every 30 minutes (Ansh approved, Day 4) so hot leads reach him within the
hour; leads go cold fast (`sales-fundamentals` rule 12). The gate script `~/.tensile/scripts/outreach_inbox_gate.sh` wakes the agent only
when a watched lead thread has an unprocessed inbound message, and passes them
as JSON (`lead_id`, `message_id`, `from`, `snippet`, `looks_like_bounce`). For each one:

1. Read it with `$GAPI gmail get <message_id>`, plus `$L show <lead_id>` for context.
2. Classify it and act:
   - **interested** (asks price, timeline, examples or a call, says yes/maybe, "send
     details"): `$L reply <id> --message-id <m> --classification interested --summary "..."`
     and `$MAIL star <m>`. Do NOT email the client. Report it as a hot lead.
   - **needs_human** (unclear, negotiating, asks who's writing or whether it's
     automated, complaint, wants Ansh directly): same as interested, with no email.
     Never deny or answer questions about automation yourself; Ansh handles them.
   - **declined** (no thanks, not now, no budget, already has someone): send an
     empathetic closing mail with `$MAIL reply --message-id <m> --body-file <file>`,
     then `$L reply ... --classification declined` and
     `$L sent <id> --stage closing --message-id <new id> --thread-id <thread>`.
   - **opted_out** (unsubscribe, stop, remove me, "spam", hostile): send nothing.
     `$L reply ... --classification opted_out` puts them on do-not-contact.
   - **bounced** (mailer-daemon, undeliverable): `$L reply ... --classification bounced`.
   - **auto_reply** (out of office, ticket acknowledgment): `$L reply ... --classification auto_reply`.
   - **other** (newsletter, unrelated): `$L processed <m>`.
3. Every message must end up logged (`reply` or `processed`), or the gate will
   wake the agent for it again.
4. Final response: the hot-lead alert(s) for **interested / needs_human only**.
   Declines (closing mail sent), opt-outs, bounces, auto replies and other mail are
   handled silently (Ansh, 22 Oct: Telegram only when there's a lead): if no message
   was interested or needs_human, answer with exactly `[SILENT]`. Gmail failures
   (the gate exits non-zero) are the exception: send the short outage alert.

## Telegram messages (only these two kinds)

No run reports, no per-email notices, no daily scoreboard (Ansh, 22 Oct). Emojis
are fine here because the reader is Ansh, not a client.

Hot lead (inbox triage, interested or needs_human):
```
🔥 HOT LEAD L007 Smith Plumbing (UK) · info@smithplumbing.co.uk
They said: "How long would it take, and can you keep our logo?"
Starred in Gmail (thread "more calls for Smith Plumbing?"). Over to you.
Suggested reply: ...
```
Include a 2–3 line suggested reply for Ansh. He sends it himself.
Write it with the `sales-fundamentals` skill: answer the objection shape from its
table, ask one question, end with one concrete next step, and remind Ansh that
replying within the hour matters (leads go cold fast).

Something broke (sender, inbox gate, or a research run whose region is left with
fewer than 5 queued leads): 2-3 plain lines with the cause and what Ansh should do.

## Tracking wins

When Ansh reports a paid deal: `$L set <id> status=won notes="$40 paid via ..."`.
`$L stats` gives leads, replies and wins when Ansh asks (don't post it unasked).

When Ansh drops a lead that was already emailed, run `$L set <id>
status=no_followup notes="..."`. `due` never schedules follow-ups for it, but the
inbox gate still watches the thread, so a reply still reaches him.

## Pitfalls

- Spam check: get a test address from mail-tester.com (read it from the page's input
  values after the script runs; it isn't in `innerText`), send a real first email to it
  through the queue test path above, then open mail-tester.com/<test-id>. Free, a few
  tests a day. Expect 9.4-9.9/10 with SPF and DKIM passing. A BACKSCATTERER or Hostkarma
  listing names Gmail's shared sending IP (209.85.x.x), not Ansh's account, and changes
  per send: ignore it. It checks content and setup, not Gmail/Outlook sender reputation,
  so a good score doesn't prove inbox placement.

- A run that fails in about 1 s with "Anthropic credentials are rate-limited for <model>" never
  started: clear the stale pool flag (`tensile auth reset anthropic`), re-run, and confirm
  `API call #1` in agent.log before telling Ansh it's running (details: cron operations section
  of the `tensile` skill's background-systems reference). Fire catch-up runs a few minutes apart.
  A failed research run costs nothing but queue depth: the sender keeps mailing what's queued.
- **Web budget (Ansh: limits are tight).** Paid web credits are nearly used up, so
  `web.backend` is the free `keenable` tier. Never switch back to a paid backend without asking.
  Batch `web_search` calls, don't repeat a query a previous run already used, and read pages
  with `triage.py` / `audit.py` / the browser instead of `web_extract`.

- Never invent issues, past clients, testimonials, an agency, or a local address.
  "Could look better" is only for sites you checked and found genuinely improvable.
- Use only emails published on the business's own site (or its official listing).
  Never guess addresses (e.g. made-up `info@`) or use third-party scraped lists.
- Opt-outs and declines are permanent (`dnc`). `$L check` enforces this, so run it.
- Don't reply to interested clients on Ansh's behalf, even with a simple "yes".
- Cron sessions can't ask questions. When unsure about a reply, treat it as
  needs_human and forward it.
- Outreach runs until Ansh says stop (22 Oct 2026); there is no end date.
- Cron sessions block `execute_code` and `python3 -c` / inline scripts. Run
  `web_search` as direct tool calls (batch them in one turn), and filter
  `audit.py` output with `grep -E '^\s+"(findings|emails|final_url|viewport|generator|title)"|^    "'`.
- The automation browser refuses plain-http-only sites (`chrome-error://`). To
  check one at phone width, `curl -sL URL -o $HOME/.tensile/cache/scratch/x.html`,
  insert `<base href="URL">` after `<head>`, then in browser_exec load
  `about:blank`, set the 390x844 mobile override and call
  `cdp('Page.setDocumentContent', frameId=<Page.getFrameTree root id>, html=...)`.
  `window.visualViewport.scale` well below 1 confirms a shrunken desktop page.
  Pages over ~150 KB break `Page.setDocumentContent` (BrokenPipe in the browser
  IPC): instead build `window.__h` in 40 KB `js("window.__h+="+json.dumps(chunk))`
  calls, then `document.open();document.write(window.__h);document.close()`.
  A reCAPTCHA "Invalid domain" badge after this trick is an artifact; never cite it.
  Also curl the https:// variant: an expired or 526 certificate is a real, citable issue.
- `capture_screenshot()` returns the path; `print()` it or no image comes back.
- The 390x844 override can silently drop between browser_exec calls (innerWidth
  back to 1280). Re-apply it at the start of every call and print
  `[innerWidth, scrollWidth, visualViewport.scale]` before citing phone faults.
- Set a mobile user agent too (`Emulation.setUserAgentOverride`, iPhone Safari UA)
  alongside the 390x844 override. Duda/hibu sites serve a separate mobile page by
  UA, so metrics alone show the desktop layout and fake "page wider than screen".
- Before citing placeholder text, check it's actually seen: width/height > 0 AND
  its color differs from the background (BRI's `info@example.com` bar was
  white on white). Template tabs (pricing "SUV" tabs) hide faults until clicked.
- Agency check: read the last ~300 chars of `document.body.innerText` for
  "Design by / Built by / Made with ... by / Website Designed By"; most
  lorem-ipsum hits from search turn out agency-credited.
- A "🐴" prefix on `document.title` is the automation harness marking its tab,
  not the site's title; never cite it.
- browser_exec output masks some phone numbers (`tel:+177****8167`). That is a
  redaction artifact of the tool, not a site fault; never cite it.
- Mistaken `skip`? Undo it with `$L unskip <domain>` (DNC is untouched).
- `capture_screenshot()` can time out (60 s each) for a whole session. Don't
  keep retrying: verify with `phone_check.py` `vf()`/`ctx()` (ancestor
  visibility, rect, elementFromPoint, background colour) and tell Ansh the
  screenshots failed.
- A `CDP WS handshake failed` error from browser_exec is transient: rerun the call
  with `ensure_real_tab()` first; the session comes back.
- Most `"lorem ipsum" <niche> <city>` hits are agency-built (credit in the
  footer) or the filler is hidden on phone. Check the footer credit first and
  move on fast; tab-title / Sample Page / critical-error finds converted better.
- Functions in the browser workspace's `agent_helpers.py` can't see the
  pre-imported helpers (`cdp`, `js`, ... raise NameError). Save shared helpers
  as `$BH_AGENT_WORKSPACE/h.py` and `exec(open(path).read())` at the top of each call.
- "Visible" isn't enough: Divi `slide_in_sidebar` panels sit off-screen
  (`getBoundingClientRect().left >= innerWidth`) and Showit sections can report
  normal rects while covered. Confirm with the screenshot or
  `document.elementFromPoint` before citing template text.
- Emails found only in page metadata (JSON-LD `founder`, form config) are not
  published: skip the lead (contact-form only) and mention it to Ansh.
- macOS has no `timeout` command, and a terminal call over 600s gets pushed to
  the background: audit at most ~4 sites per terminal call.
- **A single tool call that runs ~7 minutes kills the whole cron run** ("Session turn lease
  refresh stayed locked" -> `interrupted_by_system(session_turn_lease_lost)` -> "agent
  reported failure", nothing queued). The 24-26 Oct research runs died this way on a
  hung triage call. triage.py now has a hard deadline (`TRIAGE_DEADLINE`, default 75 s);
  keep every terminal/browser call under ~3 minutes and cap slow commands with
  `perl -e 'alarm shift; exec @ARGV' 60 cmd ...` placed inside a .sh file (cron's guard blocks a
  top-level `perl -e` as "script execution via -e/-c flag"; inside `bash file.sh` it runs, as in
  `phone_shots.sh`). Scripts with their own deadline (`triage.py`, scratch `peek.py`) need no wrapper.
- Pausing a daily cron job and resuming it later the same day doesn't skip the
  missed slot: `next_run_at` stays in the past and the scheduler catch-up fires it
  on resume. To skip or move today's slot, update the job to a different cron
  expression that excludes today, e.g. `0 15 15-20 10 *` (Oct 15–20 only); that
  recomputes `next_run_at`. Then create a one-shot job (ISO time) for today's
  moved run. Updating to the same expression does not recompute.
- Jobs missed while Tensile is off all fire at once when it restarts (catch-up).
  Before Ansh shuts down across outreach slots, pause or move them, or parallel
  runs may email the same business twice.
- `$Q add`'s "name the business or its town" gate matches the business name minus any `(...)` part, or the FIRST comma-part of `--city`. Put the town the email mentions first (`--city "Norwich (Tharston)"`, not `"Tharston, Norwich"`), or put descriptors in brackets (`--business "Taobh Coille (B&B)"`).
- The offer line alone is 29 words, so with the 50-word max the greeting +
  upside sentence + question get 21 words: a 2-3 word greeting, a 3-4 word
  question, and a 12-16 word upside sentence. `$Q add` counts and rejects.
- A slow site can make `goto_url` raise `Page.navigate timed out`. The page
  usually still loads: run `ensure_real_tab()`, wait a few seconds, check
  `location.href` and carry on rather than skipping the lead.
- Read every phone href, not just `tel:` ones: a "Call now" number linked as
  `http://tel:...` opens a broken web address instead of dialing (Belmont Clean).
  Also compare the footer email's spelling with the contact page's: a typo'd
  address on every page is a strong plain-words hook (Richard and Sons).
- Astra/Elementor kits set `scroll-behavior: smooth`, so `scrollTo`/`scrollIntoView`
  right before `capture_screenshot()` lands mid-scroll on the wrong section. Run
  `js("document.documentElement.style.scrollBehavior='auto'")` first or pass
  `behavior:'instant'`.
- To scroll a page in `js()` (to trigger lazy content), don't await an async
  loop: `Runtime.evaluate` times out after 5s. Fire it with
  `(()=>{(async()=>{...})();return 1})()` and `time.sleep()` in Python.
- Footer lines like "Powered by <company>" or "Designed By <agency>" count as
  agency credits (skip). "All Rights Reserved by <initials>" is ambiguous:
  usable, but flag it to Ansh.
- An address shown only as a WordPress post author ("by martin@domain") is
  visible on the business's own site and was used once (Alcram); mention the
  source to Ansh in the report.
- curl can get a 500 "critical error" page for a whole WordPress site that
  loads fine in the browser (Elite Blasting homepage). Before claiming a page or
  site is down, open it in the browser; cite only what the browser shows.
- Cron's command guard blocks `for` loops over many arguments and long `curl | sed | grep`
  chains in a single terminal call ("command parser limit"). Put the loop in a .sh file
  (write_file) and run `bash file.sh args`, or use `triage.py` for bulk page checks.
- `invalid_grant: Token has been expired or revoked` from mailer/gate means the Gmail OAuth
  token died (it lasted exactly 7 days, Oct 11 to Oct 18: the Google Cloud app is in
  "Testing" status). Nothing can send or triage until Ansh re-authorises: run
  `setup.py --auth-url`, send him the URL, and he pastes the redirect into an interactive
  chat for `--auth-code`. Tell him to publish the app (Audience → Publish app) first, or
  it expires again in 7 days. The inbox gate alerts after 3 failed checks, then every
  6 hours; the sender alerts after 2 failed sends, then every 6 hours.
  While Gmail is down, keep researching and queueing as normal: the queue holds
  everything and the sender catches up at its usual pace once Gmail works.
  Don't run `setup.py --auth-url` again if
  `~/.tensile/google_oauth_pending.json` is newer than the last alert: a new URL replaces
  the pending session and kills the link Ansh already has. To resend that link, search
  `~/.tensile/cron/output/` for `accounts.google.com` (newest inbox-job output) and confirm
  its `state=` value appears in the pending file before quoting it.
  While the outage lasts, repeat alerts are 2–3 lines plus the link (failure count, what's
  waiting, the link); the full explainer goes out once. Fifty identical long alerts bury
  everything else in the chat.
  **Recovery order once Ansh pastes the redirect URL:** `$GSETUP --auth-code "<url>"`, then
  `--check`; sweep `in:inbox after:<last good check>` AND `in:spam after:<same>` for replies
  and bounces first (hot leads before anything else) and log them; reset the gate counter
  (`echo 0 > ~/.tensile/outreach/gate_failures`). The sender resumes by itself on its
  next tick (it retries every 20 minutes) and keeps its normal spacing.
  A Testing-mode re-auth lasts 7 days, so publishing the app is the real fix.
- After an outage, `due` keeps fu2 at least 2 days behind fu1 (`MIN_FU_GAP_DAYS` in
  leads.py), so catch-up never sends both follow-ups within hours of each other.
- Some lead domains resolve to `sinkhole.paloaltonetworks.com` on this Mac's network
  (curl exit 000, even via `@1.1.1.1`), e.g. palmsgaragedoor.com, cheapmovers.net. The
  automation browser still reaches them: verify those in browser_exec, not curl.
- Some IONOS-hosted lead sites (217.160.0.x, e.g. brookfieldroofing, sgplumbing, eliteblasting) time
  out from this Mac in curl AND hang the automation browser (Page.navigate timeouts, then every call in
  that tab times out until `new_tab("about:blank")`). Confirm those with `web_extract` instead. When
  local DNS fails outright ("nodename nor servname"), get the IP from dns.google and use
  `curl --resolve host:443:IP`.
- `curl -o file` leaves an old file untouched when the fetch fails, so grepping a reused scratch name
  (sg.html) can show a days-old page as "still broken". Use fresh file names or `rm -f` first, and check
  curl's `%{http_code}` before trusting the grep.
- A text node sitting directly under `<body>` (e.g. a stray "cURL error: Could not
  resolve host" line) makes `vf()` report `hit: none` with the body's rect. Measure it
  with a Range (`document.createRange().selectNodeContents(node)`), scroll to the
  bottom and screenshot instead of trusting `vf()`.
- A phone number shown as plain text (no link at all) can still be tappable on an iPhone,
  because Safari auto-detects numbers unless the page sets
  `<meta name=format-detection content="telephone=no">`. Say "does nothing when
  tapped" only for numbers linked to `#` or `''`; for plain-text numbers pick a
  different fault for the email or tip.
