---
name: performance-and-load-testing
description: "Use when checking API or site speed under load, or guarding against perf regressions. k6 with thresholds, autocannon, Lighthouse CI, reading p95/p99."
version: 1.0.0
author: Tensile
license: MIT
category: testing
metadata:
  tensile:
    tags: [testing, performance, load-testing, k6, autocannon, lighthouse, latency, benchmarks]
    related_skills: [api-and-contract-testing, webapp-testing, systematic-debugging]
---

# Performance and Load Testing

## Overview

Performance testing answers a specific question: "Does checkout stay under
500 ms p95 at 200 requests per second?" or "Did this PR make the home page
slower?" Without a question and a pass/fail threshold, a load test produces
numbers nobody can act on.

**Core principle:** define the target first, encode it as a threshold that
fails the run, measure on a stable environment, and change one thing at a time.

Only load-test systems the user owns, on local or staging environments. Never
point a load generator at production or a third party without explicit permission.

## When to Use

- Before launch or a traffic event: will it hold the expected load?
- After a change to a hot path, query, cache or dependency.
- Users report slowness and you need numbers, not impressions.
- Adding a performance budget to CI (web vitals, bundle size, API latency).

## Test types

| Type | Shape | Answers |
|---|---|---|
| Smoke | 1-2 VUs, 30 s | Does the script work, baseline latency |
| Load | ramp to expected traffic, hold 5-15 min | Meets targets at normal peak? |
| Stress | ramp past expected until it breaks | Where and how does it fail? |
| Spike | sudden jump, then drop | Recovers from bursts? autoscaling? |
| Soak | moderate load for hours | Leaks, connection exhaustion, slow drift |
| Benchmark | microbenchmark of one function | Is this code path faster or slower? |

Always run smoke first.

## Procedure

### 1. Write down the target

Example: `GET /api/products` p95 < 300 ms, p99 < 800 ms, error rate < 1% at
150 req/s for 10 minutes. Get numbers from the user, an SLO, or current
production metrics. If none exist, measure a baseline and agree a target.

### 2. Write a k6 script with thresholds

```js
// load/products.js   run: k6 run load/products.js
import http from 'k6/http';
import { check, sleep } from 'k6';

const BASE = __ENV.BASE_URL || 'http://localhost:8000';

export const options = {
  scenarios: {
    browse: {
      executor: 'ramping-arrival-rate',     // open model: fixed request rate
      startRate: 10, timeUnit: '1s',
      preAllocatedVUs: 50, maxVUs: 300,
      stages: [
        { target: 150, duration: '2m' },    // ramp up
        { target: 150, duration: '10m' },   // hold
        { target: 0, duration: '1m' },      // ramp down
      ],
    },
  },
  thresholds: {
    http_req_failed: ['rate<0.01'],
    'http_req_duration{endpoint:list}': ['p(95)<300', 'p(99)<800'],
    checks: ['rate>0.99'],
  },
};

export function setup() {
  const res = http.post(`${BASE}/api/login`, JSON.stringify({ user: 'load-test', pass: __ENV.LOAD_PASS }),
    { headers: { 'Content-Type': 'application/json' } });
  return { token: res.json('token') };
}

export default function (data) {
  const res = http.get(`${BASE}/api/products?page=${Math.ceil(Math.random() * 20)}`, {
    headers: { Authorization: `Bearer ${data.token}` },
    tags: { endpoint: 'list' },
  });
  check(res, { 'status 200': r => r.status === 200, 'has items': r => r.json('items.length') > 0 });
  sleep(1);
}
```

```bash
k6 run --vus 1 --duration 30s load/products.js           # smoke (overrides scenarios)
k6 run -e BASE_URL=http://localhost:8000 load/products.js
k6 run --summary-trend-stats "avg,med,p(90),p(95),p(99),max" load/products.js
```

k6 exits non-zero when a threshold fails, so it works as a CI gate. Use
`ramping-arrival-rate` or `constant-arrival-rate` when the question is "at N
requests per second"; `ramping-vus` models a number of concurrent users and
lets throughput fall when the server slows (closed model), which can hide problems.

### 3. Quick HTTP benchmark (Node: autocannon; alternatives: oha, wrk, hey)

```bash
npx autocannon -c 50 -d 30 -p 1 http://localhost:3000/api/products
```

Good for comparing two builds of one endpoint quickly. Not a substitute for a
scenario with realistic data and mixed endpoints.

### 4. Read the results correctly

- Look at p95 and p99, not the average. Averages hide the slow tail that users feel.
- Check throughput achieved vs requested. If k6 warns about insufficient VUs or
  dropped iterations, the generator, not the server, was the limit.
- Errors first: a fast 500 is not a fast response. Tag and filter by status.
- Watch the server during the run: CPU, memory, DB connections, GC pauses,
  queue depth. The latency curve tells you that something saturated, server
  metrics tell you what.
- Compare against a baseline from the same machine and data size. Run at least
  twice; differences under ~5-10% are often noise.
- Generator and server on the same laptop compete for CPU. Note this in the report.

### 5. Web page performance

```bash
npx lighthouse http://localhost:3000 --only-categories=performance --output=json --output-path=lh.json --chrome-flags="--headless"
```

Lighthouse CI with budgets (`lighthouserc.json`):

```json
{
  "ci": {
    "collect": { "startServerCommand": "npm run start", "url": ["http://localhost:3000/"], "numberOfRuns": 3 },
    "assert": {
      "assertions": {
        "categories:performance": ["error", { "minScore": 0.9 }],
        "largest-contentful-paint": ["error", { "maxNumericValue": 2500 }],
        "cumulative-layout-shift": ["error", { "maxNumericValue": 0.1 }],
        "total-blocking-time": ["warn", { "maxNumericValue": 200 }]
      }
    }
  }
}
```

```bash
npx @lhci/cli autorun
```

Lab scores vary run to run; use the median of 3-5 runs. Real-user metrics
(Core Web Vitals: LCP, INP, CLS from field data) are the ground truth.

### 6. Microbenchmarks

Rust: `criterion` (`cargo bench`), which reports change vs the last run with
confidence intervals. JS: `vitest bench` or `tinybench`. Python:
`pytest-benchmark`. Benchmark realistic input sizes; beware the compiler
optimising away unused results (`std::hint::black_box`).

### 7. Fix and re-measure

Profile before optimising (flame graphs: `cargo flamegraph`, `py-spy`,
`clinic flame`, Chrome Performance panel). Change one thing, re-run the same
test, compare. Report before and after numbers side by side.

See `references/k6-patterns.md` for checks, groups, data files, CI and
interpreting common k6 output.

## Pitfalls

| Mistake | Fix |
|---|---|
| No threshold, just "let's see" | Agree a target and encode it as a k6 threshold |
| Reporting average latency | Report p50, p95, p99 and error rate |
| Same URL every request, hitting only cache | Vary IDs and query params from realistic data |
| Testing an empty database | Seed production-like data volume |
| Load generator saturated | Check dropped iterations and generator CPU; use more VUs or another machine |
| Running against production | Local or staging the user owns, with permission |
| Debug build or dev server | Measure release / production build |
| One run, one number | Several runs, compare against a baseline |

## Verification checklist

- [ ] Target and threshold written down before running.
- [ ] Smoke run passed before the full run.
- [ ] Ran the actual test; the summary (p95, p99, error rate, throughput, threshold result) is quoted.
- [ ] Environment noted: build type, machine, data volume, generator location.
- [ ] For a performance fix: before and after numbers from the same test and environment.
- [ ] No load sent to production or third-party hosts.

## Sources

- k6 docs: https://grafana.com/docs/k6/latest/ (thresholds, scenarios and executors, test types)
- autocannon: https://github.com/mcollina/autocannon
- Lighthouse CI: https://github.com/GoogleChrome/lighthouse-ci
- Web Vitals: https://web.dev/articles/vitals
- Criterion.rs: https://bheisler.github.io/criterion.rs/book/
