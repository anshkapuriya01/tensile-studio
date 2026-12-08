# k6 patterns and output reference

## Install

```bash
brew install k6            # macOS
docker run --rm -i --network host grafana/k6 run - < script.js
```

## Executors

| Executor | Model | Use for |
|---|---|---|
| `constant-vus` | closed | Simple fixed concurrency |
| `ramping-vus` | closed | Ramping concurrent users |
| `constant-arrival-rate` | open | Fixed requests/iterations per second |
| `ramping-arrival-rate` | open | Ramping throughput (load, stress, spike) |
| `per-vu-iterations`, `shared-iterations` | closed | Fixed amount of work (data migrations, smoke) |

Open models keep sending at the target rate even when the server slows, which
is how real traffic behaves. Closed models slow down with the server.

## Thresholds

```js
thresholds: {
  http_req_duration: ['p(95)<500', 'p(99)<1500'],
  'http_req_duration{name:checkout}': ['p(95)<800'],
  http_req_failed: [{ threshold: 'rate<0.01', abortOnFail: true, delayAbortEval: '30s' }],
  checks: ['rate>0.99'],
  iteration_duration: ['avg<3000'],
}
```

`abortOnFail` stops a stress test early once it is clearly failing.

## Grouping and naming URLs

Dynamic URLs create one metric series per URL. Name them:

```js
http.get(`${BASE}/api/orders/${id}`, { tags: { name: 'GET /api/orders/:id' } });
// or
http.get(http.url`${BASE}/api/orders/${id}`);
```

## Test data

```js
import { SharedArray } from 'k6/data';
const users = new SharedArray('users', () => JSON.parse(open('./users.json')));
export default function () {
  const u = users[__VU % users.length];
}
```

Prefer local files over remote jslib imports when working offline.

## Custom metrics

```js
import { Trend, Counter } from 'k6/metrics';
const cartTime = new Trend('cart_add_duration', true);
const soldOut = new Counter('sold_out');
cartTime.add(res.timings.duration);
```

## Browser module (front-end timings under load)

```js
import { browser } from 'k6/browser';
export const options = { scenarios: { ui: { executor: 'shared-iterations', options: { browser: { type: 'chromium' } } } } };
export default async function () {
  const page = await browser.newPage();
  await page.goto('http://localhost:3000');
  await page.close();
}
```

Run a few browser VUs alongside many protocol VUs; browsers are heavy.

## Reading the end-of-test summary

```
http_req_duration..............: avg=182ms  min=41ms  med=150ms  max=2.1s  p(90)=310ms p(95)=420ms
  { expected_response:true }...: avg=176ms ...
http_req_failed................: 0.42%  51 out of 12100
iterations.....................: 12100  134.4/s
dropped_iterations.............: 830    9.2/s
vus_max........................: 300
```

- `http_req_duration` includes waiting for the server (`http_req_waiting` is TTFB).
- `dropped_iterations` above zero with an arrival-rate executor: k6 could not
  start iterations on time (not enough VUs, or the server is too slow). The
  requested rate was not achieved; say so in the report.
- Threshold lines are marked passed or failed; the process exits 99 when a threshold fails.

## CI (GitHub Actions)

```yaml
- uses: grafana/setup-k6-action@v1
- run: npm run start & npx wait-on http://localhost:3000
- uses: grafana/run-k6-action@v1
  with:
    path: load/smoke.js
```

Run smoke and short load tests on PRs; long soak and stress tests on a schedule
against staging.

## Export results

```bash
k6 run --out json=results.json script.js
k6 run --summary-export=summary.json script.js
K6_WEB_DASHBOARD=true k6 run script.js      # live HTML dashboard on localhost:5665
```
