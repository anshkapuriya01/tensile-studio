# Bulk-unsubscribe from promotional Gmail senders

Use when the user asks to unsubscribe from promotions, newsletters or marketing mail.
The explicit request ("unsubscribe from all promotional mails") is the approval for
the whole batch: don't ask per sender. Unsubscribe only; never delete or archive
messages unless asked. Pass the user's clients and business contacts to `--keep`
(a client's sales mail can sit in Promotions).

```bash
export PATH="$HOME/.local/bin:$PATH"
GW=$HOME/.tensile/skills/productivity/google-workspace/scripts
RUN="sh $GW/tensile_run.sh"
D=$HOME/.tensile/cache/scratch/unsub      # all intermediate JSON lands here
```

## Procedure

1. **Scan:** `$RUN $GW/gmail_unsub_scan.py [--query "category:promotions"]` ->
   `senders.json`, one row per sender with the headers of its newest message.
   About 5 minutes for 1,300 messages (rate-limit retries).
2. **Dry run:** `$RUN $GW/gmail_unsub_apply.py --dry-run --keep client@x.com`; check the
   status counts and that no client is in the list.
3. **Apply:** same without `--dry-run`. Per sender: RFC 8058 one-click POST
   (`List-Unsubscribe=One-Click` to the https URL) when the `List-Unsubscribe-Post`
   header says One-Click; else the `mailto:` sent from the account; else
   `needs_browser`. A 2xx POST counts as done. Most marketing senders (80%+) finish here.
4. **Leftovers:** `$RUN $GW/gmail_unsub_links.py` -> `leftovers.json` with body
   unsubscribe links for `no_header` / `needs_browser` / `failed` senders.
5. **Browser pass** (named session): open each link. Many unsubscribe on GET (the page
   says "unsubscribed"). Others need one exact-label click ("Unsubscribe",
   "Unsubscribe from all", "No, thanks! Unsubscribe me"). Custom dropdowns asking for a
   reason: click the box, then an option by coordinates, then the now-enabled button.
   Never tick extra options such as "delete all my data". Read the page text after each
   click to confirm.
6. **Bot-blocked page** (403 or blank in the automation browser): `curl -sL -A
   "<desktop Chrome UA>"` the link from the Mac, read the `<form>` (action + hidden
   inputs) and POST it with `curl --data-urlencode name=value <action URL>`; the
   response text confirms.
7. **Report** to the user: senders done and how many of the scanned emails they cover,
   then the rest grouped as needs your login (say where: the site's email or
   notification settings), no unsubscribe option (one-off or account mail), dead link,
   kept. Offer Gmail filters for the remainder (filter creation needs the
   `gmail.settings.basic` scope, so a re-auth). Give the path of
   `~/.tensile/gmail_unsubscribed.json` (per-sender log) for resubscribing. Senders may
   take up to 10 business days to stop.

## Pitfalls

- Gmail batch requests of 50 `messages.get` calls get most items rejected (429,
  concurrent-request limit). Use batches of about 20 with `request_id=<message id>` and
  retry the failed ids with smaller batches and a pause; the scan script does this.
- `List-Unsubscribe` values can be folded across lines; strip all whitespace inside
  `<...>` before requesting, or urllib rejects the URL ("control characters").
- One-click endpoints sometimes answer 4xx (400/404/405/412); fall back to the body link.
- A sender's newest message may be a policy or terms notice without an unsubscribe link.
  Read an older marketing message from the same sender (`from:<addr> -subject:Terms`).
- Unsubscribe anchors are often labelled "Click here" right after plain "To Unsubscribe"
  text, so search the HTML around the keyword, not only anchor labels.
- Preference centres behind a login (common for social networks, blogging platforms,
  freelance marketplaces) need the user: list them with where to go instead of retrying.
