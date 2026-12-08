---
name: flaky-test-triage
description: "Use when a test passes sometimes and fails sometimes, locally or in CI. Reproduce, classify the cause, replace sleeps with real waits, quarantine."
version: 1.0.0
author: Tensile (adapted from obra/superpowers)
license: MIT
category: testing
metadata:
  tensile:
    tags: [testing, flaky-tests, ci, race-conditions, async, condition-based-waiting]
    related_skills: [systematic-debugging, playwright-e2e-testing, unit-and-integration-testing, testing-anti-patterns]
---

# Flaky Test Triage

## Overview

A flaky test passes and fails on the same code. It is either a bug in the test
or a real race in the product, and you cannot tell which until you reproduce it.
Re-running until green, adding retries or raising timeouts hides the evidence.

**Core principle:** a flake is a bug with a probability. Measure the
probability, find the cause, prove the fix by measuring again.

Debugging discipline comes from `systematic-debugging`; this skill adds the
flake-specific reproduction tools and the usual causes.

## When to Use

- CI fails, re-run passes.
- A test fails only in the full suite, only in parallel, or only on CI.
- Tests contain `sleep`, `setTimeout`, `waitForTimeout`, `time.sleep`.
- Retries are hiding failures (`passed on retry` in the report).

## Procedure

### 1. Reproduce and measure the rate

Run the single test many times. Use the bundled script or the runner's own repeat flag.

```bash
S=~/.tensile/skills/testing/flaky-test-triage/scripts
python3 $S/repeat_run.py -n 50 -- npx vitest run src/sync.test.ts -t "merges edits"
python3 $S/repeat_run.py -n 30 --parallel 4 -- pytest tests/test_sync.py::test_merge -q
```

Runner-native options:

```bash
npx playwright test e2e/cart.spec.ts --repeat-each=30 --workers=4
npx vitest run src/sync.test.ts --sequence.shuffle --retry=0
npx jest src/sync.test.ts --runInBand    # vs default parallel, to compare
pytest --count=50 tests/test_sync.py     # pytest-repeat
pytest --randomly-seed=last              # pytest-randomly: shuffled order, replay last seed
cargo test merge_ -- --test-threads=1    # vs default threads
```

Record: N runs, M failures, the exact failure messages. If it never fails
locally, add load (`--parallel`, `stress-ng`, CPU throttling in Chrome
DevTools) or run inside the CI container.

### 2. Classify

| Symptom | Likely cause |
|---|---|
| Fails alone? No. Fails in suite? Yes | Order dependence / shared state |
| Fails more with more workers | Shared resource: port, file, DB row, global, env var |
| Fails more under CPU load | Timing assumption: sleep, missing await, race |
| Fails near midnight, month end, DST, on CI in UTC | Clock or timezone dependence |
| Different failure each time | Unseeded randomness, unordered collection iteration |
| Only on CI | Resource limits, different OS/fonts/locale, missing service readiness |
| Network errors | Real external call in a test |

### 3. Fix by cause

**Timing: wait for the condition, not for a guess.**

```ts
// Bad: guess
await new Promise(r => setTimeout(r, 50));
expect(getResult()).toBeDefined();

// Good: poll the real condition with a timeout and a clear message
async function waitFor<T>(cond: () => T | undefined | null | false, what: string, timeoutMs = 5000): Promise<T> {
  const start = Date.now();
  for (;;) {
    const v = cond();
    if (v) return v;
    if (Date.now() - start > timeoutMs) throw new Error(`Timed out after ${timeoutMs}ms waiting for ${what}`);
    await new Promise(r => setTimeout(r, 10));
  }
}
const result = await waitFor(() => getResult(), 'sync result');
```

Prefer the framework's built-in waits: Playwright web-first assertions and
`expect.poll`, Testing Library `findBy*` / `waitFor`, `asyncio.wait_for` with an
event, `tokio::time::timeout` around a channel receive. Rules: call the getter
inside the loop (no stale values), always have a timeout with a descriptive
error, poll around 10 ms, not 1 ms.

A fixed delay is acceptable only when the behaviour under test is itself
time-based (debounce, throttle, TTL). Then: first wait for the triggering
condition, base the delay on the known interval, and write a comment explaining
it. Better still, use fake timers (`vi.useFakeTimers()`, `jest.advanceTimersByTime`,
`tokio::time::pause()`).

**Missing await.** An un-awaited promise lets the test finish before the work
does. Enable lint rules: `@typescript-eslint/no-floating-promises`,
`eslint-plugin-playwright` `missing-playwright-await`, `pytest-asyncio` strict mode.

**Shared state and order.** Find the polluter by bisecting the tests that run before it:

```bash
pytest --randomly-seed=12345                              # pytest-randomly: replay a failing order
pytest --lf --sw                                          # stepwise
npx jest --listTests                                      # then run halves with the victim
```

Fix with per-test setup and teardown, unique names (`user-${crypto.randomUUID()}`),
transaction rollback, `vi.restoreAllMocks()` / `afterEach` resets, and no
module-level mutable state.

**Shared resources.** Bind to port 0 and read the assigned port; use
`tmp_path` / `mkdtemp` per test; a database per worker (`sqlx::test`,
`TEST_WORKER_INDEX`, `PYTEST_XDIST_WORKER`).

**Time and randomness.** Freeze the clock (`vi.setSystemTime`, `freezegun`),
set `TZ=UTC` explicitly, seed RNGs and print the seed on failure, sort
collections before comparing.

**External services.** Stub at the network boundary (MSW, `page.route`,
respx) or run them in containers with a readiness check, never a sleep.

### 4. Prove the fix

Run the same repeat command with the same N (or more). The claim is
"failed 7 of 50 before, 0 of 50 after", with both outputs shown. Then run the
full suite once.

### 5. If you cannot fix it now: quarantine, do not delete

- Mark it skipped with a reason and a tracking issue:
  `test.fixme('flaky: races with autosave, #482')`, `@pytest.mark.skip(reason=...)`,
  `#[ignore = "flaky: #482"]`.
- Or move it to a separate non-blocking CI job that still runs and reports.
- Tell the user it is quarantined; never quietly skip.

## Retry policy

Retries (`retries: 2` in Playwright, `jest.retryTimes`, `pytest-rerunfailures`)
are a CI safety net, not a fix. Keep them at 0 locally, and treat any
"passed on retry" result as a flake that needs triage. Never add retries as the
fix for a test you were asked to repair.

## Pitfalls

| Mistake | Fix |
|---|---|
| Re-running CI until green and calling it fixed | Measure with repeated runs before and after |
| Raising a timeout from 5 s to 30 s | Find what it is waiting for; wait on that |
| Adding `sleep(1)` | Condition-based wait |
| Fixing the test when the product has a real race | If users can hit the same timing, fix the product and keep the test |
| Deleting the flaky test | Quarantine with an issue reference |
| Testing with one worker only, so the fix is never stressed | Repeat with parallelism and load |

## Verification checklist

- [ ] Failure rate measured before the fix: command, N, failure count and message quoted.
- [ ] Root cause identified and named (not "timing issue" but which wait or which shared state).
- [ ] No new sleeps, longer timeouts or retries introduced as the fix.
- [ ] Same repeat command run after the fix with zero failures; output quoted.
- [ ] Full suite run once afterwards.
- [ ] Anything quarantined is reported to the user with a reason.

## Attribution

The condition-based waiting section is adapted from `condition-based-waiting`
in https://github.com/obra/superpowers (MIT License, Copyright (c) 2025 Jesse
Vincent). Remaining text and the `repeat_run.py` script are original to Tensile.
