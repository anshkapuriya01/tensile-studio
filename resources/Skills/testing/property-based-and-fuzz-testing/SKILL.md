---
name: property-based-and-fuzz-testing
description: "Use when example tests miss edge cases in parsers, serializers or algorithms. Write properties with Hypothesis, fast-check or proptest; fuzz inputs."
version: 1.0.0
author: Tensile
license: MIT
category: testing
metadata:
  tensile:
    tags: [testing, property-based-testing, fuzzing, hypothesis, fast-check, proptest, cargo-fuzz]
    related_skills: [unit-and-integration-testing, test-driven-development, mutation-testing, systematic-debugging]
---

# Property-Based and Fuzz Testing

## Overview

An example test checks one input you thought of. A property test states a rule
that must hold for all inputs, generates hundreds of them, and when one fails,
shrinks it to a minimal counterexample. Fuzzing goes further: coverage-guided
random input for hours, hunting crashes and panics.

**Core principle:** describe what must always be true, let the tool find the
input that breaks it, then keep that input as a regression example.

## When to Use

- Parsers, serializers, encoders, formatters, query builders.
- Pure algorithms: sorting, diffing, merging, pricing, date math, CRDTs.
- Code with an obvious reference implementation or inverse.
- Anything that takes untrusted input (fuzzing).
- A bug was found with a weird input and you suspect siblings.

Less useful for: UI layout, code dominated by I/O, behaviour with no general rule.

## Finding properties

| Pattern | Rule | Example |
|---|---|---|
| Round trip | `decode(encode(x)) == x` | JSON, URL params, protobuf, base64 |
| Oracle / reference | `fast(x) == slow_but_obvious(x)` | optimized search vs linear scan |
| Invariant | some fact holds after the operation | sorted output is ordered and a permutation of input |
| Idempotence | `f(f(x)) == f(x)` | normalisation, formatting, dedupe |
| Commutativity / order independence | result ignores order | merging sets, summing line items |
| Metamorphic | a known change to input gives a known change to output | doubling all prices doubles the total |
| No crash | function returns or raises an expected error | parser never panics on any bytes |
| Model-based / stateful | system behaves like a simple model over a sequence of operations | cache vs dict, queue vs list |

Avoid re-implementing the function inside the test; that just copies the bug.

## Procedure

### 1. Start from one property and simple generators

```python
# Python: Hypothesis (pip install hypothesis), runs under pytest
from hypothesis import given, strategies as st, example
from mylib.codec import encode, decode

@given(st.dictionaries(st.text(), st.integers() | st.text() | st.none()))
@example({"": None})                     # pin known tricky cases forever
def test_round_trip(d):
    assert decode(encode(d)) == d

@given(st.lists(st.integers()))
def test_sort_is_ordered_permutation(xs):
    out = my_sort(xs)
    assert all(a <= b for a, b in zip(out, out[1:]))
    assert sorted(out) == sorted(xs)
```

```ts
// TypeScript: fast-check (npm i -D fast-check), works in Vitest or Jest
import fc from 'fast-check';
import { test } from 'vitest';
import { parseDuration, formatDuration } from './duration';

test('format then parse returns the same milliseconds', () => {
  fc.assert(
    fc.property(fc.integer({ min: 0, max: 10 ** 10 }), ms => {
      return parseDuration(formatDuration(ms)) === ms;
    }),
  );
});
```

```rust
// Rust: proptest (dev-dependency proptest = "1")
use proptest::prelude::*;

proptest! {
    #[test]
    fn round_trip(s in ".*") {
        prop_assert_eq!(unescape(&escape(&s)).unwrap(), s);
    }

    #[test]
    fn total_is_order_independent(mut items in prop::collection::vec(0u32..10_000, 0..50)) {
        let a = total(&items);
        items.reverse();
        prop_assert_eq!(a, total(&items));
    }
}
```

### 2. Run it, read the shrunk counterexample

```bash
pytest tests/test_codec.py -q
npx vitest run src/duration.test.ts
cargo test round_trip
```

On failure each tool prints the minimal input (Hypothesis `Falsifying example:`,
fast-check `Counterexample: [...]` plus `seed` and `path`, proptest
`minimal failing input:`). That input is the bug report.

### 3. Turn the counterexample into a permanent test

- Hypothesis: add `@example(...)`; its database (`.hypothesis/`) also replays failures.
- fast-check: pass `{ seed, path }` to `fc.assert` to replay, then add an explicit example test.
- proptest: failures are saved to `proptest-regressions/`; commit that directory.

Then fix the code (seen failing first, as `test-driven-development` requires).

### 4. Build better generators

- Constrain at generation time, not with filters: `st.integers(min_value=1)`
  instead of `assume(x > 0)`. Heavy filtering slows runs and triggers health-check errors.
- Compose domain objects: `st.builds(Order, qty=st.integers(1, 99), sku=st.from_regex(r"[A-Z]{3}-\d{4}", fullmatch=True))`,
  `fc.record({...})`, `prop_compose!`.
- Include nasty values on purpose: empty, unicode (`st.text()` already does),
  NaN and infinities, very large numbers, duplicate keys, deep nesting.

### 5. Stateful / model-based tests for APIs with many operations

```python
from hypothesis.stateful import RuleBasedStateMachine, rule, invariant
from hypothesis import strategies as st

class CacheVsDict(RuleBasedStateMachine):
    def __init__(self):
        super().__init__()
        self.real, self.model = LRUCache(capacity=1000), {}

    @rule(k=st.text(max_size=3), v=st.integers())
    def put(self, k, v):
        self.real.put(k, v); self.model[k] = v

    @rule(k=st.text(max_size=3))
    def get(self, k):
        assert self.real.get(k) == self.model.get(k)

TestCache = CacheVsDict.TestCase
```

fast-check has `fc.commands` / `fc.modelRun`; proptest has `proptest-state-machine`.

### 6. Fuzz untrusted-input code

```bash
# Rust
cargo install cargo-fuzz
cargo fuzz init && cargo fuzz add parse_header
cargo +nightly fuzz run parse_header -- -max_total_time=300
```

```rust
// fuzz/fuzz_targets/parse_header.rs
#![no_main]
use libfuzzer_sys::fuzz_target;
fuzz_target!(|data: &[u8]| { let _ = mycrate::parse_header(data); });
```

Python: `atheris` (coverage-guided) or Hypothesis with `st.binary()`. Go: native
`go test -fuzz=FuzzParse`. Crashing inputs land in `fuzz/artifacts/`; add each
as a regression test. Fuzzing is for local or scheduled CI runs, not every PR.

## Settings for CI

```python
from hypothesis import settings, HealthCheck
settings.register_profile("ci", max_examples=500, deadline=None)
settings.register_profile("dev", max_examples=50)
# conftest.py: settings.load_profile(os.getenv("HYPOTHESIS_PROFILE", "dev"))
```

fast-check: `fc.assert(prop, { numRuns: 500 })`. proptest: `PROPTEST_CASES=500`.
Keep runs deterministic enough to debug: always print the seed on failure.

## Pitfalls

| Mistake | Fix |
|---|---|
| Property re-implements the code under test | Use round trip, invariants or a deliberately simple oracle |
| `assume()` / `.filter()` rejecting most inputs | Generate valid inputs directly |
| Floats compared with `==` | Tolerance, or exclude NaN explicitly and reason about it |
| Ignoring the shrunk example and fixing a guess | Reproduce the exact counterexample first |
| Not committing regression files | Commit `proptest-regressions/`, add `@example` |
| Huge generated structures make tests slow | Bound sizes (`max_size`, `0..50`) |
| Fuzzing in every PR | Time-boxed scheduled job; PRs run the property tests |

## Verification checklist

- [ ] Each property was run and its real output shown (pass count or counterexample).
- [ ] Property was checked for teeth: break the code briefly and confirm the property fails.
- [ ] Every counterexample found is kept as an explicit regression example.
- [ ] Bug fixes: the counterexample test was seen failing before the fix and passing after.
- [ ] Generators produce edge cases (empty, unicode, extremes) without heavy filtering.
- [ ] Seed / replay info is printed on failure; CI profile configured.

## Sources

- Hypothesis: https://hypothesis.readthedocs.io (and "What you can generate", stateful testing)
- fast-check: https://fast-check.dev/docs/introduction/
- proptest book: https://proptest-rs.github.io/proptest/
- cargo-fuzz / Rust Fuzz Book: https://rust-fuzz.github.io/book/
- Property patterns: https://fsharpforfunandprofit.com/posts/property-based-testing-2/
