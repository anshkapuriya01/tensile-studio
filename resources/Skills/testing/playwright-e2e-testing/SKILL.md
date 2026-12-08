---
name: playwright-e2e-testing
description: "Use when writing or fixing a committed Playwright end-to-end suite. Role locators, web-first assertions, fixtures, auth state, traces, CI."
version: 1.0.0
author: Tensile
license: MIT
category: testing
metadata:
  tensile:
    tags: [testing, e2e, playwright, browser, ci, visual-regression]
    related_skills: [webapp-testing, flaky-test-triage, testing-anti-patterns, test-driven-development]
---

# Playwright End-to-End Testing

## Overview

End-to-end tests drive the real app through a real browser the way a user
does. They are the most expensive tests to write, run and maintain, so keep
them for critical user journeys (sign up, log in, checkout, the one workflow
the product exists for) and push everything else down to unit and integration
tests (`unit-and-integration-testing`).

**Core principle:** test what the user sees and does, through the accessibility
tree, and let Playwright's auto-waiting do the timing.

For one-off checks the agent runs to verify its own change, use `webapp-testing`.
This skill is for the committed suite under `tests/` or `e2e/`.

## When to Use

- Adding an E2E test for a new user journey or a reproduced UI bug.
- Setting up Playwright Test in a project (`@playwright/test`).
- Fixing slow, flaky or brittle E2E tests.
- Wiring E2E tests into CI.

## Setup

```bash
npm init playwright@latest          # creates playwright.config.ts, tests/, CI workflow
npx playwright install --with-deps chromium
```

Minimal config that starts the app itself:

```ts
// playwright.config.ts
import { defineConfig, devices } from '@playwright/test';

export default defineConfig({
  testDir: './e2e',
  fullyParallel: true,
  forbidOnly: !!process.env.CI,          // fail CI if a test.only slipped in
  retries: process.env.CI ? 2 : 0,       // retries hide flakes locally; see flaky-test-triage
  workers: process.env.CI ? 2 : undefined,
  reporter: process.env.CI ? [['html', { open: 'never' }], ['github']] : 'list',
  use: {
    baseURL: 'http://localhost:5173',
    trace: 'on-first-retry',
    screenshot: 'only-on-failure',
  },
  webServer: {
    command: 'npm run dev -- --port 5173 --strictPort',
    url: 'http://localhost:5173',
    reuseExistingServer: !process.env.CI,
    timeout: 120_000,
  },
  projects: [
    { name: 'setup', testMatch: /.*\.setup\.ts/ },
    { name: 'chromium', use: { ...devices['Desktop Chrome'], storageState: 'playwright/.auth/user.json' }, dependencies: ['setup'] },
  ],
});
```

Python projects: `pip install pytest-playwright`, then tests receive a `page`
fixture and run with `pytest --browser chromium`. The rules below apply the same way.

## Procedure

### 1. Pick the journey and write the test as a user story

One test per behaviour a user cares about. Name it after the outcome.

```ts
import { test, expect } from '@playwright/test';

test('user can add an item to the cart and see the total update', async ({ page }) => {
  await page.goto('/products/espresso-machine');
  await page.getByRole('button', { name: 'Add to cart' }).click();

  const cart = page.getByRole('navigation').getByRole('link', { name: /cart/i });
  await expect(cart).toHaveText(/1 item/);

  await cart.click();
  await expect(page.getByRole('row', { name: /Espresso machine/ })).toBeVisible();
  await expect(page.getByTestId('cart-total')).toHaveText('$249.00');
});
```

### 2. Locators: user-facing first

Priority: `getByRole` > `getByLabel` > `getByPlaceholder` > `getByText` >
`getByAltText`/`getByTitle` > `getByTestId` > CSS/XPath.

- Role locators double as an accessibility check: if you cannot find the button
  by role and name, a screen reader user cannot either. Fix the markup.
- Chain and filter instead of long selectors:
  `page.getByRole('listitem').filter({ hasText: 'Milk' }).getByRole('button', { name: 'Remove' })`.
- Generate candidates with `npx playwright codegen http://localhost:5173`, then clean them up.

### 3. Assertions: web-first only

```ts
await expect(page.getByText('Saved')).toBeVisible();     // retries until timeout
expect(await page.getByText('Saved').isVisible()).toBe(true); // checks once: flaky
```

Use `toHaveURL`, `toHaveText`, `toHaveCount`, `toBeEnabled`, `toHaveValue`.
Use `expect.poll(() => fn())` for non-DOM conditions, and `expect.soft` when you
want all failures from one test reported at once.

Never use `page.waitForTimeout()` in a committed test.

### 4. Authenticate once, reuse state

```ts
// e2e/auth.setup.ts
import { test as setup, expect } from '@playwright/test';

setup('authenticate', async ({ page }) => {
  await page.goto('/login');
  await page.getByLabel('Email').fill(process.env.E2E_USER!);
  await page.getByLabel('Password').fill(process.env.E2E_PASSWORD!);
  await page.getByRole('button', { name: 'Sign in' }).click();
  await expect(page).toHaveURL('/dashboard');
  await page.context().storageState({ path: 'playwright/.auth/user.json' });
});
```

Add `playwright/.auth/` to `.gitignore`. Credentials come from environment
variables pointing at a test account, never from source. Faster still: log in
through the API with `request.post('/api/login')` and save that state.

### 5. Isolate data with fixtures

Each test creates what it needs and does not depend on another test's leftovers.

```ts
// e2e/fixtures.ts
import { test as base } from '@playwright/test';

type Fixtures = { project: { id: string; name: string } };

export const test = base.extend<Fixtures>({
  project: async ({ request }, use) => {
    const res = await request.post('/api/projects', { data: { name: `p-${Date.now()}` } });
    const project = await res.json();
    await use(project);
    await request.delete(`/api/projects/${project.id}`);
  },
});
export { expect } from '@playwright/test';
```

Seed through the API or the database, not by clicking through setup screens.
Stub only third-party services you do not control (`page.route('**/stripe.com/**', ...)`).

### 6. Visual comparisons (sparingly)

```ts
await expect(page).toHaveScreenshot('pricing.png', { maxDiffPixelRatio: 0.01, mask: [page.getByTestId('clock')] });
```

Screenshots differ across OS and fonts: generate baselines in the same Docker
image CI uses (`mcr.microsoft.com/playwright`), mask dynamic regions, and update
deliberately with `--update-snapshots` after reviewing the diff.

### 7. Run, debug, read traces

```bash
npx playwright test                         # all
npx playwright test e2e/cart.spec.ts -g "total update"
npx playwright test --ui                    # watch mode with time travel
npx playwright test --debug                 # inspector
npx playwright test --trace on              # force traces
npx playwright show-trace test-results/**/trace.zip
npx playwright show-report
```

The trace shows each action, DOM snapshot before and after, network and console.
Read it before changing a failing test.

### 8. CI

Install browsers with `npx playwright install --with-deps`, upload
`playwright-report/` and `test-results/` as artifacts on failure, shard large
suites with `--shard=1/4`. See `references/ci-and-config.md`.

## Pitfalls

| Mistake | Fix |
|---|---|
| `waitForTimeout(2000)` | Web-first assertion on the condition you are waiting for |
| `page.$('.btn-primary')` / XPath | `getByRole('button', { name })` |
| Tests that depend on run order | Fixtures create and clean their own data; `fullyParallel: true` exposes this |
| Logging in through the UI in every test | Setup project plus `storageState` |
| Asserting on exact copy that marketing changes weekly | Assert on role and a stable part of the name, or a test id |
| E2E test for every validation rule | Unit-test the rules; one E2E for the happy path and one for the main error |
| Retries masking real flakes | Treat a test that passed on retry as flaky and triage it |
| Snapshot baselines from a Mac compared on Linux CI | Generate baselines in the CI image |
| Hitting real payment or email providers | `page.route` stubs or provider sandboxes |

## Verification checklist

- [ ] New test was run and seen failing first (for a bug: failing for the reported reason).
- [ ] After the change, `npx playwright test <file>` passes; the real output is quoted.
- [ ] Ran the new test at least `--repeat-each=5` locally with no failures.
- [ ] No `waitForTimeout`, no `test.only`, no CSS/XPath where a role locator works.
- [ ] Test creates its own data and passes when run alone and in parallel.
- [ ] Secrets come from env vars; `.auth/` is gitignored.
- [ ] On failure you read the trace before editing the test.
