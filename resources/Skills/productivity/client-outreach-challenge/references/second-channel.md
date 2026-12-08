# Second channel: WhatsApp only (Ansh sends, Tensile prepares)

> **STOPPED 17 Oct 2026.** Ansh: "No more WhatsApp outreach." `outreach-dm-list` is
> paused. Kept as history only; do not run this procedure unless Ansh restarts it.

Ansh approved this on Day 3: leads that didn't reply to the email get one short
WhatsApp message. **WhatsApp only (Ansh's rule, Day 4): he does not send
Instagram or Facebook DMs, so never list them.** Tensile can't send WhatsApp
messages and must not automate Ansh's account (bans). Tensile prepares a list of
tap-to-send links; Ansh sends them himself from his phone.

If Ansh asks about Tensile's own WhatsApp channel (the gateway bridge): advise against
linking his outreach number (+91 8320357793, in every signature) during the challenge.
The bridge is unofficial (ban risk), it must not send cold messages, and with default
settings it answers unknown senders with a pairing code, which a lead would see. If he
wants to chat with Tensile on WhatsApp later, use a separate prepaid number and set
`whatsapp.unauthorized_dm_behavior: ignore`.

## Daily list (cron `outreach-dm-list`, 12:00 IST)

```bash
DM="python3 $S/dm.py"
$DM candidates --limit 10      # emailed on an earlier IST day, no real reply, not dropped, not yet listed
```
Each candidate comes with `channels`: `whatsapp` (wa.me links on the site) and
`mobile` (UAE 9715..., UK 447..., Ireland 3538x... numbers, likely on WhatsApp).
`candidates` only returns leads that have one of these; `render` refuses any
channel other than whatsapp.

Use the whatsapp link number first, else the mobile number. US/Canada numbers
aren't treated as WhatsApp (low usage there) unless the site has a wa.me link.

Write a plan file `$HOME/.tensile/cache/scratch/outreach/dm_plan_<date>.json`:
`[{"id": "L006", "channel": "whatsapp", "target": "971501234567", "text": "..."}]`
then `$DM render <plan> --mark`. The output IS the Telegram list: each link
opens WhatsApp with the message already typed.

Always `--mark`, so a lead is never listed twice. Numbers stay digits-only (no
"+"), which wa.me needs.

## Message rules (same voice as the emails)

- 45–70 words, plain non-technical words, no `>` or backtick characters.
- Say who you are and that you emailed: "Hi <name/team>, this is Ansh, a freelance
  web developer. I emailed you yesterday about your website: ..."
- 1–2 real faults from the lead's `issues`, in plain words, plus one dry line.
- Offer: "My offer: I redesign your website first. Like it? Pay $40 and it goes
  live. Don't like it? You owe nothing. Interested?"
- One message per lead, ever. No second DM.

## Telegram format

Header with the count and best send times: UAE now, UK/Ireland after 13:30 IST,
USA/Canada after 19:30 IST. Then the rendered list. Remind Ansh to tell Tensile
when someone answers on WhatsApp, so the lead can be updated with
`$L reply <id> --message-id dm-whatsapp-<date> --classification ... --summary ...`.
`dm_log.json` records `sent: true/false`; leads listed on Instagram/Facebook
before the WhatsApp-only rule are marked `sent: false` (never sent).
