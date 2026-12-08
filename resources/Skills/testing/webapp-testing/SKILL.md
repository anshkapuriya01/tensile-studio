---
name: webapp-testing
description: "Use when you must verify a local web app works in a real browser yourself. Starts the server, drives headless Playwright, reports real results."
version: 1.0.0
author: Tensile (adapted from anthropics/skills webapp-testing)
license: Apache-2.0
category: testing
metadata:
  tensile:
    tags: [testing, playwright, browser, verification, local-server, smoke-test]
    related_skills: [playwright-e2e-testing, dogfood, flaky-test-triage, systematic-debugging]
---

# Web App Testing (agent-driven verification)

## Overview

After changing a web app, "it compiles" is not evidence that it works. This skill
is for the agent to check the running app itself: start the dev server, load the
page in headless Chromium, interact, assert, capture console errors and a
screenshot, and report what actually happened.

This is a verification loop for the current task, not a test suite. When the
checks are worth keeping, promote them into a committed Playwright suite with
`playwright-e2e-testing`. For open-ended bug hunting across a whole app, use
`dogfood`.

**Core principle:** do not tell the user the UI works until a browser has shown
you that it does, and you can quote the output.

## When to Use

- You changed frontend code, routing, forms or styling and need to confirm it renders and behaves.
- A user reports "the button does nothing" and you want to reproduce it.
- You need a screenshot or console log of a local page.
- Backend plus frontend must both be up for a check (multiple servers).

Not for: production or third-party sites (the helpers refuse non-localhost URLs),
load testing (`performance-and-load-testing`), or API-only checks (`api-and-contract-testing`).

## Setup (once per machine)

```bash
python3 -m pip install playwright
python3 -m playwright install chromium
```

For Node projects that already use `@playwright/test`, `npx playwright install chromium`
is enough and you can write the check in JS instead.

## Helper scripts

Run them with `--help` first and treat them as black boxes; you rarely need to read the source.

- `scripts/with_server.py` - starts one or more servers, waits until each port
  accepts TCP connections, runs your command, then kills the whole server process
  group. Fails fast with the last 40 log lines if a server crashes or never binds.
- `scripts/check_page.py` - one-shot smoke check: loads a URL, waits for expected
  text or ARIA roles, records console errors, page errors and failed requests,
  writes a screenshot, prints `RESULT: PASS` or `RESULT: FAIL`.

```bash
S=~/.tensile/skills/testing/webapp-testing/scripts   # or the repo path
python3 $S/with_server.py --help
python3 $S/check_page.py --help
```

## Procedure

### 1. Find how the app starts

Read `package.json` scripts, `Makefile`, `pyproject.toml`, `Procfile` or the README.
Note the command and the port (Vite 5173, Next 3000, Django 8000, Flask 5000,
Rails 3000). Pin the port explicitly if the tool might pick another one
(`vite --port 5173 --strictPort`).

### 2. Decide: quick smoke check or scripted flow

```
Need only "page loads, text X visible, no console errors"?
  yes -> check_page.py
  no  -> write a short Playwright script (step 4)
Server already running?
  yes -> pass only --port (it waits, does not start anything)
  no  -> pass --server and --port
```

### 3. Quick smoke check

```bash
python3 $S/with_server.py --server "npm run dev -- --port 5173 --strictPort" --port 5173 -- \
  python3 $S/check_page.py http://localhost:5173 \
    --expect-role "heading:Dashboard" --expect-text "Welcome back" \
    --screenshot "$TMPDIR/dashboard.png"
```

Backend and frontend together:

```bash
python3 $S/with_server.py \
  --server "cd api && uvicorn main:app --port 8000" --port 8000 \
  --server "cd web && npm run dev -- --port 5173 --strictPort" --port 5173 \
  -- python3 check_signup.py
```

### 4. Scripted flow (reconnaissance, then action)

When you do not know the page structure, look before you click. Print the
accessible roles first, then write the interaction using what you found.

```python
# recon.py - list what a user (and a screen reader) can see
from playwright.sync_api import sync_playwright

with sync_playwright() as p:
    browser = p.chromium.launch(headless=True)
    page = browser.new_page()
    page.goto("http://localhost:5173/signup")
    page.wait_for_load_state("networkidle")
    print(page.locator("body").aria_snapshot())   # Playwright >= 1.49
    for el in page.get_by_role("button").all():
        print("button:", el.inner_text())
    page.screenshot(path="recon.png", full_page=True)
    browser.close()
```

```python
# check_signup.py - the actual check; exits non-zero on failure
import sys
from playwright.sync_api import sync_playwright, expect

errors = []
with sync_playwright() as p:
    browser = p.chromium.launch(headless=True)
    page = browser.new_page()
    page.on("console", lambda m: errors.append(m.text) if m.type == "error" else None)
    page.on("pageerror", lambda e: errors.append(str(e)))

    page.goto("http://localhost:5173/signup")
    page.get_by_label("Email").fill("new.user@example.test")
    page.get_by_label("Password").fill("correct horse battery staple")
    page.get_by_role("button", name="Create account").click()

    expect(page).to_have_url("http://localhost:5173/welcome")
    expect(page.get_by_role("heading", name="Welcome")).to_be_visible()
    page.screenshot(path="after-signup.png")
    browser.close()

if errors:
    print("console/page errors:", *errors, sep="\n  ")
    sys.exit(1)
print("signup flow: PASS")
```

`expect(...)` retries until the condition holds or times out (5 s default), so
you do not need sleeps. See `references/playwright-python-cheatsheet.md` for
locators, waits, network capture and file uploads.

### 5. Read the result honestly

- Quote the PASS/FAIL lines and any console errors in your reply.
- If you captured a screenshot and can view images, look at it; otherwise say you did not inspect it visually.
- On failure, open the server log path printed by `with_server.py` before guessing.
- A failing check is a finding. Fix the app (or the check, if the check was wrong), then run it again.

## Pitfalls

| Mistake | Fix |
|---|---|
| Inspecting the DOM right after `goto` on a client-rendered app | Wait for a real condition (`expect(locator).to_be_visible()`) or `networkidle` first |
| `time.sleep(3)` before clicking | Use `expect` or `locator.wait_for()`; see `flaky-test-triage` |
| CSS selectors like `div > div:nth-child(3) button` | `get_by_role`, `get_by_label`, `get_by_text`, `get_by_test_id` |
| Port already used by a stale dev server | `with_server.py` refuses to start a second one; stop the old process or reuse it with `--port` only |
| Dev server picked a different port | Pass `--strictPort` / `--port` to the dev server |
| Leaving servers running after the check | Let `with_server.py` own them; it kills the process group on exit |
| Headed browser on a CI or remote box | Always `headless=True` unless the user asked to watch |
| Testing against production by accident | Helpers reject non-localhost URLs; keep it that way |
| Claiming "verified" after only a build | Verification means a browser run with quoted output |

## Verification checklist

- [ ] Server started by the helper (or confirmed already running) and the port was reported ready.
- [ ] The check ran and its actual output (PASS/FAIL lines, console errors) is quoted in the reply.
- [ ] Console errors and page errors were looked at, not ignored.
- [ ] If fixing a bug: the check was run before the fix and seen failing for the reported reason.
- [ ] After the fix, the same check passes; nothing else was changed to make it pass.
- [ ] No servers left running unless the user asked (`--keep-running`).
- [ ] Checks worth keeping were proposed as a committed Playwright test.

## Attribution

Workflow (server helper plus reconnaissance-then-action) adapted from the
`webapp-testing` skill in https://github.com/anthropics/skills, licensed under
Apache-2.0, Copyright 2026 Anthropic, PBC. The helper scripts and text here
were rewritten for Tensile; changes include localhost enforcement, process-group
cleanup, log tails on failure and the `check_page.py` smoke checker.
