# Playwright Test: CI and configuration reference

## GitHub Actions

```yaml
name: e2e
on: [push, pull_request]
jobs:
  e2e:
    runs-on: ubuntu-latest
    timeout-minutes: 30
    strategy:
      fail-fast: false
      matrix:
        shard: [1/4, 2/4, 3/4, 4/4]
    steps:
      - uses: actions/checkout@v4
      - uses: actions/setup-node@v4
        with: { node-version: 22, cache: npm }
      - run: npm ci
      - run: npx playwright install --with-deps chromium
      - run: npx playwright test --shard=${{ matrix.shard }}
        env:
          E2E_USER: ${{ secrets.E2E_USER }}
          E2E_PASSWORD: ${{ secrets.E2E_PASSWORD }}
      - uses: actions/upload-artifact@v4
        if: ${{ !cancelled() }}
        with:
          name: playwright-report-${{ strategy.job-index }}
          path: |
            playwright-report/
            test-results/
          retention-days: 7
```

Merge sharded reports with the `blob` reporter and
`npx playwright merge-reports --reporter html ./all-blob-reports`.

## Running in the official container (stable screenshots)

```bash
docker run --rm --ipc=host -v "$PWD":/work -w /work \
  mcr.microsoft.com/playwright:v1.49.0-noble \
  npx playwright test --update-snapshots
```

Match the image tag to the `@playwright/test` version in `package.json`.

## Useful config options

| Option | Purpose |
|---|---|
| `timeout` | Per-test timeout (default 30 s) |
| `expect.timeout` | Per-assertion retry window (default 5 s) |
| `use.actionTimeout` | Max time for click/fill etc. (default none) |
| `use.navigationTimeout` | Max time for goto/waitForURL |
| `use.testIdAttribute` | Change `data-testid` to e.g. `data-test` |
| `use.locale`, `use.timezoneId` | Deterministic dates and formatting |
| `use.colorScheme` | `dark` / `light` |
| `use.video` | `retain-on-failure` for hard-to-read failures |
| `grep`, `grepInvert` | Tag filtering: `test('x @smoke', ...)` then `--grep @smoke` |
| `globalSetup` | Seed a database once before all tests |
| `webServer` array | Start API and frontend together |

## Tags and annotations

```ts
test('checkout @smoke', async ({ page }) => { /* ... */ });
test.fixme('known broken on Safari', async () => {});
test.skip(({ browserName }) => browserName === 'webkit', 'clipboard API unsupported');
test.slow();                       // triples the timeout for this test
test.describe.configure({ mode: 'serial' }); // only when steps truly depend on each other
```

## Mocking the network in Playwright Test

```ts
await page.route('**/api/recommendations', route =>
  route.fulfill({ status: 200, json: [{ id: 1, name: 'Stub item' }] }));

await page.routeFromHAR('fixtures/api.har', { url: '**/api/**', update: false });
```

Use HAR replay for third-party APIs; keep your own backend real in E2E tests.

## API testing inside Playwright

```ts
test('API creates an order', async ({ request }) => {
  const res = await request.post('/api/orders', { data: { sku: 'ABC', qty: 1 } });
  expect(res.status()).toBe(201);
  expect(await res.json()).toMatchObject({ sku: 'ABC', qty: 1 });
});
```

## Component testing

`@playwright/experimental-ct-react` (and vue/svelte) mounts a single component in a
real browser. Prefer Vitest browser mode or Testing Library for most component
tests; reach for this when the component depends on real layout or browser APIs.

Sources: https://playwright.dev/docs/best-practices, https://playwright.dev/docs/ci,
https://playwright.dev/docs/test-configuration
