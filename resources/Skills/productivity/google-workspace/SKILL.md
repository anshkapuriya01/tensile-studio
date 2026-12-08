---
name: google-workspace
description: "Gmail, Calendar, Drive, Docs, Sheets via gws CLI or Python."
version: 1.2.0
author: Nous Research
license: MIT
platforms: [linux, macos, windows]
required_credential_files:
  - path: google_token.json
    description: Google OAuth2 token (created by setup script)
  - path: google_client_secret.json
    description: Google OAuth2 client credentials (downloaded from Google Cloud Console)
metadata:
  tensile:
    tags: [Google, Gmail, Calendar, Drive, Sheets, Docs, Contacts, Email, OAuth]
    related_skills: [himalaya]
---

# Google Workspace

Gmail, Calendar, Drive, Contacts, Sheets, and Docs — through Tensile-managed OAuth and a thin CLI wrapper. When `gws` is installed, the skill uses it as the execution backend for broader Google Workspace coverage; otherwise it falls back to the bundled Python client implementation.

## References

- `references/gmail-search-syntax.md` — Gmail search operators (is:unread, from:, newer_than:, etc.)
- `references/daily-brief.md` — daily/morning brief procedure: schedule + conflicts + meeting prep + urgent mail from Gmail and Calendar. Load it when the user asks for a morning brief, meeting preparation, or "what's on my calendar and what email needs attention."
- `references/gmail-bulk-unsubscribe.md` — unsubscribe from all promotional/newsletter senders: scan → one-click/mailto → body links in the browser → grouped report. Load it when the user asks to unsubscribe from promotions or marketing mail.

## Scripts

- `scripts/setup.py` — OAuth2 setup (run once to authorize)
- `scripts/google_api.py` — compatibility wrapper CLI. It prefers `gws` for operations when available, while preserving Tensile' existing JSON output contract.
- `scripts/tensile_run.sh` — runs either script under the Tensile runtime interpreter (with `tensile_bootstrap`), where the Google client libraries are importable. The `GSETUP`/`GAPI` shorthands below use it.
- `scripts/gmail_unsub_scan.py`, `scripts/gmail_unsub_apply.py`, `scripts/gmail_unsub_links.py` — bulk-unsubscribe pipeline (run through `tensile_run.sh`; see `references/gmail-bulk-unsubscribe.md`).

## First-Time Setup

The setup is fully non-interactive — you drive it step by step so it works
on CLI, Telegram, Discord, or any platform.

Run both scripts under the Tensile runtime, never a bare `python`/`python3`.
The Google libraries are a PM-managed extra that becomes importable only after
`import tensile_bootstrap`, and the `tensile` launcher is a shell wrapper, so its
shebang doesn't tell you the interpreter. `scripts/tensile_run.sh` gets the
interpreter and bootstrap from `tensile --print-runtime-command`. A bare
interpreter can still answer `--check` when no token exists (it exits before
touching the Google libraries), so a passing `--check` does not prove the
runtime is right. `--install-deps` syncs Tensile' declared Google extra through
PM; after syncing, restart Tensile and rerun the OAuth command. If Tensile is not
importable, use `tensile setup` first rather than installing packages with pip.

Define the shorthands first:

```bash
GW="${TENSILE_HOME:-$HOME/.tensile}/skills/productivity/google-workspace/scripts"
GSETUP="sh $GW/tensile_run.sh $GW/setup.py"
GAPI="sh $GW/tensile_run.sh $GW/google_api.py"
$GSETUP --help   # flags differ between script versions; check before Step 3
```

### Step 0: Check if already set up

```bash
$GSETUP --check
```

If it prints `AUTHENTICATED`, skip to Usage — setup is already done.

### Step 1: Triage — ask the user what they need

Before starting OAuth setup, ask the user TWO questions. They are independent,
so ask both in one `clarify` call:

**Question 1: "What Google services do you need? Just email, or also
Calendar/Drive/Sheets/Docs?"**

- **Email only** → They don't need this skill at all. Use the `himalaya` skill
  instead — it works with a Gmail App Password (Settings → Security → App
  Passwords) and takes 2 minutes to set up. No Google Cloud project needed.
  Load the himalaya skill and follow its setup instructions.

- **Email + Calendar** → Continue with this skill and limit the scopes to
  email + calendar in Step 3.

- **Calendar/Drive/Sheets/Docs only** → Continue with this skill and limit the
  scopes to that set in Step 3.

- **Full Workspace access** → Continue with this skill and request all scopes.

**Question 2: "Does your Google account use Advanced Protection (hardware
security keys required to sign in)? If you're not sure, you probably don't
— it's something you would have explicitly enrolled in."**

- **No / Not sure** → Normal setup. Continue below.
- **Yes** → Their Workspace admin must add the OAuth client ID to the org's
  allowed apps list before Step 4 will work. Let them know upfront.

### Step 2: Create OAuth credentials (one-time, ~5 minutes)

Tell the user:

> You need a Google Cloud OAuth client. This is a one-time setup:
>
> 1. Create or select a project:
>    https://console.cloud.google.com/projectselector2/home/dashboard
> 2. Enable the required APIs from the API Library:
>    https://console.cloud.google.com/apis/library
>    Enable only the APIs for the chosen services: Gmail API, Google Calendar API,
>    Google Drive API, Google Sheets API, Google Docs API, People API (contacts)
> 3. Configure the consent screen. A new project can't create an OAuth client
>    until this exists: https://console.cloud.google.com/auth/overview →
>    Get started → any app name, audience **External**, your email
> 4. Add your Google account as a test user:
>    https://console.cloud.google.com/auth/audience
>    Audience → Test users → Add users
>    Then click **Publish app** ("In production") on the same page once setup works.
>    While an External app stays in Testing, Google revokes its refresh token 7 days after
>    each sign-in, so anything unattended (cron mail jobs) silently dies after a week.
>    For a personal app, publishing needs no verification; the consent screen just shows
>    an "unverified app" warning (Advanced → Go to the app).
> 5. Create the OAuth client here:
>    https://console.cloud.google.com/apis/credentials
>    Create Credentials → OAuth client ID → Application type "Desktop app" → Create
> 6. Download the JSON file and tell me the file path
>
> Important Tensile CLI note: if the file path starts with `/`, do NOT send only the bare path as its own message in the CLI, because it can be mistaken for a slash command. Send it in a sentence instead, like:
> `The JSON file path is: ~/Downloads/client_secret_....json`

Once they provide the path:

```bash
$GSETUP --client-secret /path/to/client_secret.json
```

If they paste the raw client ID / client secret values instead of a file path,
write a valid Desktop OAuth JSON file for them yourself, save it somewhere
explicit (for example `~/Downloads/tensile-google-client-secret.json`), then run
`--client-secret` against that file.

### Step 3: Get authorization URL

How you narrow scopes depends on the script version, so check `$GSETUP --help`:

- **`--services` is listed** → pass the Step 1 set, e.g.
  `$GSETUP --auth-url --services email,calendar --format json`, and send the
  `auth_url` field.
- **`--services` is not listed** → `$GSETUP --auth-url` prints the bare URL and
  always requests every scope (Gmail, Calendar, Drive, Contacts, Sheets, Docs).
  Tell the user to untick the services they didn't choose on Google's consent
  screen; warning them in Step 2 is better still. The exchange stores only the
  granted scopes, so a later `AUTHENTICATED (partial)` from `--check` is
  expected and is not a failure.

Agent rules for this step:
- Send the exact URL to the user as a single line.
- Tell the user that the browser will likely fail on `http://localhost:1` after approval, and that this is expected.
- Tell them to copy the ENTIRE redirected URL from the browser address bar.
- If the user gets `Error 403: access_denied`, send them directly to `https://console.cloud.google.com/auth/audience` to add themselves as a test user.
- Don't rerun `--auth-url` while the user still holds an earlier link: it replaces the pending
  session in `~/.tensile/google_oauth_pending.json`, and the link they have stops working. To
  resend, reuse the link whose `state=` matches the pending file.

### Step 4: Exchange the code

The user will paste back either a URL like `http://localhost:1/?code=4/0A...&scope=...`
or just the code string. Either works. The `--auth-url` step stores a temporary
pending OAuth session locally so `--auth-code` can complete the PKCE exchange
later, even on headless systems:

```bash
$GSETUP --auth-code "THE_URL_OR_CODE_THE_USER_PASTED"   # add --format json only if --help lists it
```

Prefer the full redirect URL to the bare code: the script reads its `scope=`
parameter to record which scopes were actually granted.

If `--auth-code` fails because the code expired, was already used, or came from
an older browser tab, send the user a fresh URL immediately. Newer script
versions include one as `fresh_auth_url` in the JSON failure output. Older ones
only print `ERROR: Token exchange failed`, so rerun `$GSETUP --auth-url`, which
replaces the pending session. Have the user retry with the newest browser
redirect only.

### Step 5: Verify

```bash
$GSETUP --check
```

Should print `AUTHENTICATED`. Setup is complete — the token refreshes automatically from now on,
except while the app is still in Testing (see Step 2 item 4: re-auth every 7 days).

### Notes

- Token is stored at `~/.tensile/google_token.json` and auto-refreshes.
- Pending OAuth session state/verifier are stored temporarily at `~/.tensile/google_oauth_pending.json` until exchange completes.
- If `gws` is installed, `google_api.py` points it at the same `~/.tensile/google_token.json` credentials file. Users do not need to run a separate `gws auth login` flow.
- To revoke: `$GSETUP --revoke`

## Usage

All commands go through the API script. Like setup, it must run under the
Tensile runtime:

```bash
GW="${TENSILE_HOME:-$HOME/.tensile}/skills/productivity/google-workspace/scripts"
GAPI="sh $GW/tensile_run.sh $GW/google_api.py"
```

### Gmail

```bash
# Search (returns JSON array with id, from, subject, date, snippet)
$GAPI gmail search "is:unread" --max 10
$GAPI gmail search "from:boss@company.com newer_than:1d"
$GAPI gmail search "has:attachment filename:pdf newer_than:7d"

# Read full message (returns JSON with body text)
$GAPI gmail get MESSAGE_ID

# Send
$GAPI gmail send --to user@example.com --subject "Hello" --body "Message text"
$GAPI gmail send --to user@example.com --subject "Report" --body "<h1>Q4</h1><p>Details...</p>" --html
$GAPI gmail send --to user@example.com --subject "Hello" --from '"Research Agent" <user@example.com>' --body "Message text"

# Reply (automatically threads and sets In-Reply-To)
$GAPI gmail reply MESSAGE_ID --body "Thanks, that works for me."
$GAPI gmail reply MESSAGE_ID --from '"Support Bot" <user@example.com>' --body "Thanks"

# Labels
$GAPI gmail labels
$GAPI gmail modify MESSAGE_ID --add-labels LABEL_ID
$GAPI gmail modify MESSAGE_ID --remove-labels UNREAD
```

### Calendar

```bash
# List events (defaults to next 7 days)
$GAPI calendar list
$GAPI calendar list --start 2026-03-01T00:00:00Z --end 2026-03-07T23:59:59Z

# Create event (ISO 8601 with timezone required)
$GAPI calendar create --summary "Team Standup" --start 2026-03-01T10:00:00-06:00 --end 2026-03-01T10:30:00-06:00
$GAPI calendar create --summary "Lunch" --start 2026-03-01T12:00:00Z --end 2026-03-01T13:00:00Z --location "Cafe"
$GAPI calendar create --summary "Review" --start 2026-03-01T14:00:00Z --end 2026-03-01T15:00:00Z --attendees "alice@co.com,bob@co.com"

# Delete event
$GAPI calendar delete EVENT_ID
```

### Drive

```bash
# Search existing files
$GAPI drive search "quarterly report" --max 10
$GAPI drive search "mimeType='application/pdf'" --raw-query --max 5

# Get metadata for a single file
$GAPI drive get FILE_ID

# Upload a local file (auto-detects MIME type)
$GAPI drive upload /path/to/report.pdf
$GAPI drive upload /path/to/image.png --name "Logo.png" --parent FOLDER_ID

# Download (binary files download as-is; Google-native files export to a
# sensible default — Docs→pdf, Sheets→csv, Slides→pdf, Drawings→png)
$GAPI drive download FILE_ID
$GAPI drive download DOC_ID --output ~/doc.pdf
$GAPI drive download DOC_ID --export-mime text/plain --output ~/doc.txt

# Create a folder
$GAPI drive create-folder "Reports"
$GAPI drive create-folder "Q4" --parent FOLDER_ID

# Share
$GAPI drive share FILE_ID --email alice@example.com --role reader
$GAPI drive share FILE_ID --email alice@example.com --role writer --notify
$GAPI drive share FILE_ID --type anyone --role reader        # anyone with link
$GAPI drive share FILE_ID --type domain --domain example.com --role reader

# Delete — defaults to trash (reversible). Use --permanent to skip the trash.
$GAPI drive delete FILE_ID
$GAPI drive delete FILE_ID --permanent
```

### Contacts

```bash
$GAPI contacts list --max 20
```

### Sheets

```bash
# Create a new spreadsheet
$GAPI sheets create --title "Q4 Budget"
$GAPI sheets create --title "Inventory" --sheet-name "Stock"

# Read
$GAPI sheets get SHEET_ID "Sheet1!A1:D10"

# Write
$GAPI sheets update SHEET_ID "Sheet1!A1:B2" --values '[["Name","Score"],["Alice","95"]]'

# Append rows
$GAPI sheets append SHEET_ID "Sheet1!A:C" --values '[["new","row","data"]]'
```

### Docs

```bash
# Read (a tabbed Doc returns a "tabs" array; single-tab and legacy Docs also return "body")
$GAPI docs get DOC_ID
$GAPI docs get DOC_ID --tab TAB_ID     # read one tab of a tabbed Doc

# Create a new Doc (optionally seeded with body text)
$GAPI docs create --title "Meeting Notes"
$GAPI docs create --title "Draft" --body "First paragraph..."

# Append text to the end of an existing Doc
$GAPI docs append DOC_ID --text "Additional content to append"
$GAPI docs append DOC_ID --tab TAB_ID --text "..."   # --tab required when the Doc has multiple tabs
```

## Output Format

All commands return JSON. Parse with `jq` or read directly. Key fields:

- **Gmail search**: `[{id, threadId, from, to, subject, date, snippet, labels}]`
- **Gmail get**: `{id, threadId, from, to, subject, date, labels, body}`
- **Gmail send/reply**: `{status: "sent", id, threadId}`
- **Calendar list**: `[{id, summary, start, end, location, description, htmlLink}]`
- **Calendar create**: `{status: "created", id, summary, htmlLink}`
- **Drive search**: `[{id, name, mimeType, modifiedTime, webViewLink}]`
- **Drive get**: `{id, name, mimeType, modifiedTime, size, webViewLink, parents, owners}`
- **Drive upload**: `{status: "uploaded", id, name, mimeType, webViewLink}`
- **Drive download**: `{status: "downloaded", id, name, path, mimeType}`
- **Drive create-folder**: `{status: "created", id, name, webViewLink}`
- **Drive share**: `{status: "shared", permissionId, fileId, role, type}`
- **Drive delete**: `{status: "trashed" | "deleted", fileId, permanent}`
- **Contacts list**: `[{name, emails: [...], phones: [...]}]`
- **Sheets get**: `[[cell, cell, ...], ...]`
- **Sheets create**: `{status: "created", spreadsheetId, title, spreadsheetUrl}`
- **Docs create**: `{status: "created", documentId, title, url}`
- **Docs append**: `{status: "appended", documentId, inserted_at, characters}`

## Rules

1. **Never send email, create/delete calendar events, delete Drive files, share files, or modify Docs/Sheets without confirming with the user first.** Show what will be done (recipients, file IDs, content, share role) and ask for approval. For `drive delete`, prefer the default trash (reversible) over `--permanent`.
2. **Check auth before first use** — run `$GSETUP --check`. If it fails, guide the user through setup.
3. **Use the Gmail search syntax reference** for complex queries — load it with `skill_view("google-workspace", file_path="references/gmail-search-syntax.md")`.
4. **Calendar times must include timezone** — always use ISO 8601 with offset (e.g., `2026-03-01T10:00:00-06:00`) or UTC (`Z`).
5. **Respect rate limits** — avoid rapid-fire sequential API calls. Batch reads when possible, but keep Gmail batch requests to about 20 calls and retry failed ids: batches of 50 `messages.get` get most items rejected with 429 (concurrent-request limit).

## Troubleshooting

| Problem | Fix |
|---------|-----|
| `NOT_AUTHENTICATED` | Run setup Steps 2-5 above |
| `REFRESH_FAILED` | Token revoked or expired — redo Steps 3-5 |
| `invalid_grant: Token has been expired or revoked` exactly 7 days after sign-in | The OAuth app is in Testing. Redo Steps 3-5 (one link, see Step 3 rules) and have the user click **Publish app** on the Audience page so it stops recurring. |
| `HttpError 403: Insufficient Permission` | Missing API scope — `$GSETUP --revoke` then redo Steps 3-5 |
| `AUTHENTICATED (partial)` or "Token missing scopes" | Expected when the user unticked services they don't need, so ignore it unless a service they want fails. To add a service later, or to grant upgraded write scopes (Drive write/delete, Docs create/edit), run `$GSETUP --revoke` and then redo Steps 3-5. |
| `HttpError 403: Access Not Configured` | API not enabled — user needs to enable it in Google Cloud Console |
| `ModuleNotFoundError` | Usually a bare `python` was used, so run through the `tensile_run.sh` shorthands. If it persists under the Tensile runtime, run `$GSETUP --install-deps`, restart Tensile, and rerun. |
| `tensile_run.sh` can't parse the runtime | Run `tensile --print-runtime-command` and use its interpreter with `-I`: add the tensile root it shows to `sys.path`, `import tensile_bootstrap`, then `runpy.run_path` the script. |
| Advanced Protection blocks auth | Workspace admin must allowlist the OAuth client ID |

## Revoking Access

```bash
$GSETUP --revoke
```
