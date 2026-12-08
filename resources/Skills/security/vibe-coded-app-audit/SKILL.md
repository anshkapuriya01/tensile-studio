---
name: vibe-coded-app-audit
description: "Use when auditing an AI-generated (vibe-coded) app before or after launch."
category: security
version: 1.0.0
author: Tensile
license: MIT
platforms: [linux, macos, windows]
metadata:
  tensile:
    category: security
    tags: [security, vibe-coding, ai-generated, supabase, firebase, nextjs, secrets, rls, audit, scanner]
    related_skills: [attacker-mindset-web-security, test-driven-development]
---

# Vibe-Coded App Audit

AI app builders and coding agents produce apps that work in the demo and leak
in production. The failures repeat: secrets in the browser bundle, databases
reachable with the public key and no Row Level Security, auth that only exists
in the UI, unauthenticated API routes, unverified webhooks, and LLM endpoints
anyone can burn money on. Real incidents and research: `references/sources.md`.
Pattern catalogue with fixes: `references/patterns.md`.

## The Iron Rules

```
1. SCOPE: audit only the user's own project / systems they are authorised to test.
   Never probe someone else's deployed app, Supabase project or Firebase bucket.
2. FIX, DON'T JUST REPORT: every confirmed finding gets a fix in the code/config.
3. PROVE IT: a test or local proof-of-concept request that worked before the fix
   and fails after it.
4. REPORT: list what was fixed, the proof, and what the user must do (rotate keys).
```

## When to Use

- The project was built with Lovable, Bolt, v0, Base44, Replit, Cursor, Claude Code or similar, or the user says "vibe-coded"
- Before launch / before "share on Twitter" / after a "someone accessed my data" scare
- Any Supabase, Firebase, Next.js, Vite+React or Express app with auth and user data

## Procedure

### 1. Run the scanner (2 minutes)

```bash
python3 scripts/audit.py /path/to/project            # human summary, exit 1 if HIGH findings
python3 scripts/audit.py /path/to/project --json > audit.json
python3 scripts/audit.py /path/to/project --online   # also: do all npm/PyPI deps actually exist?
python3 scripts/audit.py /path/to/project --include-build   # after `npm run build`: keys in .next/dist bundles
```

Stdlib only. Finds: hard-coded keys (Stripe, AWS, OpenAI, Anthropic, GitHub,
Slack, SendGrid, Supabase secret / service_role JWTs, private keys, DB URLs),
secrets behind `NEXT_PUBLIC_`/`VITE_`/`REACT_APP_`/`EXPO_PUBLIC_` prefixes,
`.env` tracked by git, wildcard/reflecting CORS, `dangerouslySetInnerHTML`/
`innerHTML`/`v-html`/`|safe`, `eval`/`new Function`, string-built SQL, command
injection, Next.js route handlers and server actions without auth checks,
Stripe webhooks without `constructEvent`, LLM calls without rate limiting,
system-prompt interpolation, Supabase service role in client code, Supabase
tables created without RLS, open Firebase rules, `rejectUnauthorized: false` /
`verify=False`, `DEBUG = True`, verbose error responses, mass assignment, unsafe
deserialization, JWT without verification, unpinned and non-existent dependencies.
Secrets are redacted in output. Suppress a reviewed line with `// audit: ignore`.

The scanner is a heuristic triage tool: treat each finding as a lead to confirm,
and a clean scan as "no obvious patterns", not "secure".

### 2. Manual checks the scanner can't do

1. **Database exposure (highest impact).** Supabase: in the SQL editor of the user's own project run
   `select relname from pg_class c join pg_namespace n on n.oid=c.relnamespace where n.nspname='public' and c.relkind='r' and not c.relrowsecurity;`
   — every row is a table the anon key can reach. Then read each policy: `using (true)` is the same as no RLS.
   Firebase: open `firestore.rules` / `storage.rules` / Realtime DB rules; anything `if true` or test-mode dates is open.
2. **Prove the anon key can't read others' data** (local or the user's own project):
   ```bash
   curl -s "$SUPABASE_URL/rest/v1/profiles?select=*" -H "apikey: $ANON_KEY" -H "Authorization: Bearer $ANON_KEY"
   ```
   Expected after the fix: `[]` or a permission error, not other users' rows.
3. **Auth only in the UI?** Find every route/server action/edge function (see `attacker-mindset-web-security` Phase 2) and
   call each mutating one with no session and with a second user's session. Middleware-only auth is not enough.
4. **The shipped bundle.** `npm run build` then `rg -n "sk_live|sk-proj|sk-ant|service_role|sb_secret|AKIA" .next/static dist build`.
5. **LLM features.** Who can call them? Rate limit per user? `max_tokens` set? Provider spend cap set?
   Does user/retrieved content reach the system prompt or tools (prompt injection)? Is model output rendered as HTML?
6. **Payments.** Webhook verifies the signature over the **raw** body; prices/amounts computed server-side; order state only changes from verified webhooks.
7. **Storage.** Buckets holding IDs/selfies/documents are private with signed, short-lived URLs (the Tea breach was an open Firebase bucket).
8. **Errors and debug.** Trigger a 500 locally: stack traces, SQL or env values in the response? `DEBUG`/dev mode in the production env?
9. **Headers.** `python3 ../attacker-mindset-web-security/scripts/check_headers.py http://localhost:3000/`.
10. **Dependencies.** `--online` flags names that don't exist (hallucinated → slopsquatting bait). For brand-new packages: `npm view <pkg> time.created repository.url`.

### 3. Fix

Use `references/patterns.md` for vulnerable → fixed code per pattern. Priorities:
1. Anything giving unauthenticated read/write of user data (RLS, open rules, service role in client, unauthenticated routes).
2. Leaked secrets — remove from code **and tell the user to rotate them now**; a key that was in a bundle or a commit is compromised even after deletion.
3. Payment/webhook integrity, LLM cost abuse.
4. Injection/XSS sinks, CORS, headers, debug, verbose errors.

### 4. Prove

- Write a regression test per fix that performs the attack (anon read of another user's row, unauthenticated POST,
  forged webhook without signature, 11th LLM call in a minute → 429, `<img onerror>` rendered as text).
  Run it red before the fix, green after.
- Re-run `python3 scripts/audit.py <project>`; the fixed findings must be gone. Paste before/after counts.
- For RLS: the curl above returns `[]` with the anon key, and a signed-in user sees only their own rows.

### 5. Report

```
## Vibe-coded app audit — <project>
Scanner: before HIGH 9 / MEDIUM 6 → after HIGH 0 / MEDIUM 1 (reviewed: <reason>)
| # | Finding | Where | Fix | Proof |
|---|---------|-------|-----|-------|
| 1 | profiles table without RLS | supabase/migrations/001.sql:1 | enable RLS + owner policy | tests/rls.test.ts red→green; anon curl → [] |
## You must do
- Rotate: OPENAI key (was VITE_OPENAI_API_KEY in the bundle), Supabase service_role key
- Set a monthly spend cap in the OpenAI dashboard
```

## Common Pitfalls

- **"The anon key is in the bundle, so rotate it."** The Supabase anon/publishable key and Firebase web config are public by design; the fix is RLS / security rules. The **service_role** / `sb_secret_` key is the one that must never ship.
- **RLS enabled with `using (true)`** — enabled but open. Read every policy.
- **Deleting the leaked key from the latest commit only.** It's still in git history and in every deployed bundle — rotate.
- **Trusting `"use client"` boundaries.** Anything imported into a client component ships to the browser.
- **Server actions feel like functions** — they are public HTTP endpoints; check auth inside each one.
- **Adding auth to middleware only** — authorise in the handler/data layer as well.
