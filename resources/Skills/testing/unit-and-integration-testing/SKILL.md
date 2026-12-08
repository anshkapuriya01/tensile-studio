---
name: unit-and-integration-testing
description: "Use when writing unit or integration tests in Vitest, Jest, pytest or cargo test. Behaviour-first tests, right-sized doubles, MSW, real databases."
version: 1.0.0
author: Tensile
license: MIT
category: testing
metadata:
  tensile:
    tags: [testing, unit-tests, integration-tests, vitest, jest, pytest, cargo-test, testing-library, msw, testcontainers]
    related_skills: [test-driven-development, testing-anti-patterns, api-and-contract-testing, property-based-and-fuzz-testing, mutation-testing]
---

# Unit and Integration Testing

## Overview

Most of a project's confidence should come from fast tests that exercise real
code through its public interface. Two shapes are common:

- **Test pyramid** (Mike Cohn): many unit tests, fewer integration, few E2E.
- **Testing trophy** (Kent C. Dodds): static checks at the base, then a thick
  layer of integration tests, fewer unit and E2E tests. "Write tests. Not too
  many. Mostly integration."

They agree on the important part: as few E2E tests as you can get away with,
and lower-level tests that would still pass after a refactor. Pick the lowest
level that can catch the bug you are worried about.

**Core principle:** a test should fail when behaviour breaks and keep passing
when only the implementation changes.

For the write-test-first discipline, follow `test-driven-development`. This skill
covers how to write the tests well in each ecosystem.

## When to Use

- Adding tests for new code or a reproduced bug.
- Choosing between a unit test, an integration test and a mock.
- Testing UI components, code that calls HTTP APIs, or code that uses a database.
- Setting up a test runner in a project that has none.

## Procedure

### 1. Find the existing setup and copy its conventions

Look for `vitest.config.*`, `jest.config.*`, `pytest.ini` / `[tool.pytest.ini_options]`,
`conftest.py`, `#[cfg(test)]` modules, `tests/` folders. Use the same runner,
file naming, helpers and fixture style. Run the existing suite once before
changing anything so you know the baseline (some projects start red).

### 2. Decide the level

| What can break | Test level |
|---|---|
| Pure logic: parsing, pricing, validation, state reducers | Unit, no doubles |
| A component's rendering and interaction | Component test with Testing Library |
| Your code plus HTTP calls to another service | Integration with MSW / respx / wiremock |
| Your code plus a database, queue, cache | Integration against the real thing in a container |
| Whole user journey across services | E2E (`playwright-e2e-testing`), sparingly |

### 3. Write the test: Arrange, Act, Assert

One behaviour per test, named as a sentence about behaviour.

```ts
// Vitest (Jest is near-identical: replace vi with jest)
import { describe, it, expect } from 'vitest';
import { applyDiscount } from './pricing';

describe('applyDiscount', () => {
  it('caps percentage discounts at the item price', () => {
    expect(applyDiscount({ price: 20 }, { percent: 150 })).toBe(0);
  });

  it.each([
    [100, 10, 90],
    [100, 0, 100],
    [0, 50, 0],
  ])('price %i with %i%% off is %i', (price, percent, expected) => {
    expect(applyDiscount({ price }, { percent })).toBe(expected);
  });
});
```

```python
# pytest
import pytest
from shop.pricing import apply_discount

@pytest.mark.parametrize("price,percent,expected", [(100, 10, 90), (100, 0, 100), (0, 50, 0)])
def test_discount(price, percent, expected):
    assert apply_discount(price, percent) == expected

def test_negative_percent_is_rejected():
    with pytest.raises(ValueError, match="percent"):
        apply_discount(100, -5)
```

```rust
// cargo test: unit tests live beside the code; integration tests in tests/
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caps_discount_at_price() {
        assert_eq!(apply_discount(20, 150), 0);
    }

    #[test]
    #[should_panic(expected = "negative")]
    fn rejects_negative_percent() {
        apply_discount(100, -5);
    }
}
```

### 4. Components: query like a user (Testing Library)

Guiding principle: "The more your tests resemble the way your software is used,
the more confidence they can give you." Query priority: `getByRole` >
`getByLabelText` > `getByPlaceholderText` > `getByText` > `getByDisplayValue` >
`getByAltText` / `getByTitle` > `getByTestId`.

```tsx
import { render, screen } from '@testing-library/react';
import userEvent from '@testing-library/user-event';
import { LoginForm } from './LoginForm';

it('shows an error when the password is empty', async () => {
  const user = userEvent.setup();
  render(<LoginForm onSubmit={() => {}} />);

  await user.type(screen.getByLabelText(/email/i), 'a@b.test');
  await user.click(screen.getByRole('button', { name: /sign in/i }));

  expect(await screen.findByRole('alert')).toHaveTextContent(/password is required/i);
});
```

- `getBy*` throws if missing, `queryBy*` returns null (use for "not present"),
  `findBy*` waits (use for async UI).
- Prefer `userEvent` over `fireEvent`; it fires the full event sequence.
- Do not reach into component state, instance methods or CSS class names.

### 5. HTTP dependencies: intercept at the network boundary

Mock Service Worker intercepts real `fetch`/XHR, so your client code, headers and
JSON parsing are all exercised.

```ts
import { http, HttpResponse } from 'msw';
import { setupServer } from 'msw/node';

const server = setupServer(
  http.get('https://api.example.test/users/:id', ({ params }) =>
    HttpResponse.json({ id: params.id, name: 'Ada' })),
);
beforeAll(() => server.listen({ onUnhandledRequest: 'error' }));
afterEach(() => server.resetHandlers());
afterAll(() => server.close());

it('renders a server error', async () => {
  server.use(http.get('https://api.example.test/users/:id', () => new HttpResponse(null, { status: 500 })));
  // render and assert the error state
});
```

Python: `respx` (httpx) or `responses` (requests). Rust: `wiremock` or `mockito`.
Keep handler payloads in sync with the real API (`api-and-contract-testing`).

### 6. Databases and infrastructure: use the real thing

Mocking an ORM tests your mock. Run the real engine in a throwaway container.

```python
# pytest + testcontainers
import pytest
from testcontainers.postgres import PostgresContainer

@pytest.fixture(scope="session")
def pg_url():
    with PostgresContainer("postgres:16-alpine") as pg:
        yield pg.get_connection_url()

@pytest.fixture
def db(pg_url):
    conn = connect(pg_url); run_migrations(conn)
    tx = conn.begin()
    yield conn
    tx.rollback()              # each test sees a clean database
```

Node: `@testcontainers/postgresql`. Rust: `testcontainers` crate, or `sqlx::test`
which gives each test its own database. SQLite in place of Postgres hides real
differences (types, locking, JSON operators); avoid it unless production uses SQLite.

### 7. Choosing a test double

| Double | Use for |
|---|---|
| Real object | Default. Fast, deterministic code needs no double |
| Fake (in-memory repo, fake clock) | Slow or nondeterministic collaborators you own |
| Stub (canned answer) | Forcing a branch: "the payment API returns 402" |
| Spy / mock (records calls) | When the call itself is the behaviour: "sends exactly one email" |

Control time and randomness instead of mocking everything:
`vi.useFakeTimers()` / `vi.setSystemTime()`, `freezegun` or `time-machine` in
Python, an injected `Clock` trait in Rust; seed random generators.

Before mocking, read `testing-anti-patterns`.

### 8. Run and read the output

```bash
npx vitest run path/to/file.test.ts -t "caps percentage"
npx jest path/to/file.test.ts -t "caps percentage"
pytest tests/test_pricing.py -k discount -x -q
cargo test caps_discount -- --nocapture
```

Then run the whole suite before you report done.

## Pitfalls

| Mistake | Fix |
|---|---|
| Asserting a mock was called instead of checking the outcome | Assert on returned value, rendered output or stored state |
| One test checks five behaviours | Split; the name should say exactly what broke |
| Shared mutable fixtures leaking between tests | Fresh setup per test; transaction rollback for DBs |
| `getByTestId` everywhere | Role and label queries; test ids only when nothing user-facing exists |
| Tests depend on the current date or locale | Fake timers, fixed TZ (`TZ=UTC`), explicit locale |
| Unhandled network calls in unit tests | MSW `onUnhandledRequest: 'error'` |
| Coverage as the goal | Coverage shows untested code, not tested code; see `mutation-testing` |
| Snapshot of a whole component tree | Explicit assertions on what matters |

## Verification checklist

- [ ] Ran the existing suite first and recorded the baseline.
- [ ] Each new test was seen failing before the code change (bug fixes: for the reported reason).
- [ ] New tests pass; the command and its real output are quoted.
- [ ] Full suite passes afterwards, or pre-existing failures are named explicitly.
- [ ] No test depends on order, wall-clock time, network or another test's data.
- [ ] Mocks only at boundaries you do not own; databases tested for real where it matters.
- [ ] Test names describe behaviour, not function names.

## Sources

- Testing Library guiding principles and query priority: https://testing-library.com/docs/guiding-principles, https://testing-library.com/docs/queries/about
- Testing trophy: https://kentcdodds.com/blog/the-testing-trophy-and-testing-classifications
- Test pyramid: https://martinfowler.com/articles/practical-test-pyramid.html
- MSW: https://mswjs.io/docs, Testcontainers: https://testcontainers.com
- Vitest https://vitest.dev, Jest https://jestjs.io, pytest https://docs.pytest.org, Rust book ch. 11 https://doc.rust-lang.org/book/ch11-00-testing.html
