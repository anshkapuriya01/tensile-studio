---
name: mutation-testing
description: "Use when you need to know whether tests would catch real bugs, beyond coverage. Run Stryker, mutmut or cargo-mutants and kill surviving mutants."
version: 1.0.0
author: Tensile
license: MIT
category: testing
metadata:
  tensile:
    tags: [testing, mutation-testing, stryker, mutmut, cargo-mutants, test-quality, coverage]
    related_skills: [testing-anti-patterns, unit-and-integration-testing, property-based-and-fuzz-testing, test-driven-development]
---

# Mutation Testing

## Overview

Coverage tells you which lines ran during tests, not whether any test would
notice if those lines were wrong. Mutation testing makes small deliberate bugs
(mutants) in your code, such as `>` to `>=`, `+` to `-`, `true` to `false`, or
deleting a function body, and runs the tests against each one. If a test fails,
the mutant is killed. If all tests still pass, it survived: you found behaviour
that no test checks.

**Core principle:** a surviving mutant is a bug your tests would let through.
Either add a test that kills it or explain why the change is not observable.

## When to Use

- Code is "100% covered" but bugs still slip through.
- Reviewing the strength of tests an agent (or anyone) just wrote.
- Critical logic: money, permissions, parsing, state machines.
- Deciding where to invest more tests.

Not for: a whole large codebase on every commit (too slow). Scope it to changed
files or critical modules.

## Tools

| Language | Tool | Install |
|---|---|---|
| JS / TS | StrykerJS | `npm init stryker@latest` |
| C# / Scala | Stryker.NET / Stryker4s | see stryker-mutator.io |
| Python | mutmut | `pip install mutmut` |
| Python (alt) | cosmic-ray | `pip install cosmic-ray` |
| Rust | cargo-mutants | `cargo install --locked cargo-mutants` |
| Java | PIT (pitest) | Maven/Gradle plugin |
| Go | gremlins, go-mutesting | `go install` |

## Procedure

### 1. Start from a green, fast, deterministic suite

Mutation testing runs your tests many times. Flaky tests produce false kills
and false survivors; fix them first (`flaky-test-triage`). Run the suite and
note its duration.

### 2. Run scoped to the code you care about

```bash
# StrykerJS
npx stryker run --mutate "src/pricing/**/*.ts"
# incremental on later runs: only re-test what changed
npx stryker run --incremental
```

Minimal `stryker.config.json`:

```json
{
  "$schema": "./node_modules/@stryker-mutator/core/schema/stryker-schema.json",
  "testRunner": "vitest",
  "mutate": ["src/pricing/**/*.ts", "!src/**/*.test.ts"],
  "reporters": ["clear-text", "html", "progress"],
  "coverageAnalysis": "perTest",
  "thresholds": { "high": 85, "low": 70, "break": 60 }
}
```

```bash
# mutmut (Python, v3): configure in pyproject.toml
#   [tool.mutmut]
#   paths_to_mutate = ["src/shop/pricing.py"]
#   tests_dir = ["tests/"]
mutmut run
mutmut results            # lists survived mutants
mutmut show <mutant-name> # the diff for one mutant
mutmut browse             # interactive TUI
```

```bash
# cargo-mutants (Rust)
cargo mutants --list                     # what it would mutate
cargo mutants -f src/pricing.rs          # one file
cargo mutants --in-diff <(git diff main) # only lines changed vs main
cargo mutants -j 4                       # parallel jobs
# results in mutants.out/: caught.txt, missed.txt, timeout.txt, unviable.txt
```

### 3. Triage each survivor

For every surviving mutant, look at the diff and ask:

1. **Real gap**: the change alters behaviour a caller would notice, and no test
   checks it. Write a test that fails on the mutant and passes on the original.
2. **Equivalent mutant**: the change cannot be observed (for example `i < len`
   vs `i != len` in a loop that only increments by one). Mark it ignored with a
   comment (`// Stryker disable next-line ...: reason`, `# pragma: no mutate`,
   `#[mutants::skip]` with a reason).
3. **Unimportant code**: logging, debug output. Exclude from mutation in config
   rather than writing pointless tests.

Example survivor:

```diff
- if (qty > 10) discount = 0.1;
+ if (qty >= 10) discount = 0.1;
```

Surviving means no test uses `qty = 10`. Add a boundary test:

```ts
it('does not discount exactly 10 items', () => {
  expect(discountFor({ qty: 10 })).toBe(0);
});
it('discounts 11 items', () => {
  expect(discountFor({ qty: 11 })).toBe(0.1);
});
```

### 4. Confirm the new test kills the mutant

Apply the mutant by hand (or re-run the tool scoped to that file) and watch the
new test fail; restore the original and watch it pass. This is the same "see it
fail first" rule from `test-driven-development`.

### 5. Report the score honestly

Mutation score = killed / (total - equivalent - unviable). Report it per module
with the list of remaining survivors and why each was left. Do not chase 100%;
70-85% on critical code is strong. Timeouts usually count as killed (an infinite
loop was detected) but check they are not just a slow suite.

### 6. In CI

Run incrementally or only on changed files for PRs (`stryker --incremental`,
`cargo mutants --in-diff`), full runs nightly. Use Stryker's `break` threshold
or a script over `mutants.out/missed.txt` to fail the build.

## Common mutation operators

Arithmetic (`+` to `-`), relational (`<` to `<=`), logical (`&&` to `||`),
negation removal, boolean literals, return value replacement (return `0`,
`""`, `None`, `Default::default()`), statement or block deletion, string
literal emptied, array literal emptied, optional chaining removed.

## Pitfalls

| Mistake | Fix |
|---|---|
| Running on the whole monorepo and giving up after 6 hours | Scope with `--mutate`, `-f`, `paths_to_mutate`, `--in-diff` |
| Flaky suite | Fix flakes first; mutation results will be noise otherwise |
| Writing tests that assert implementation to kill mutants | Kill with behaviour-level assertions on boundaries and outputs |
| Treating the score as a target to game | Read the survivors; the list matters more than the number |
| Ignoring equivalent mutants silently | Mark with a reason so reviewers can check |
| Committing tool output folders | Gitignore `reports/`, `.stryker-tmp/`, `mutants.out/`, `mutants/` |

## Verification checklist

- [ ] Suite was green and stable before mutating.
- [ ] Tool actually ran; the summary (killed, survived, timeout, score) is quoted.
- [ ] Each survivor was triaged as real gap, equivalent, or excluded, with reasons.
- [ ] Each new test was seen failing against its mutant and passing on the original code.
- [ ] Re-run shows those mutants killed; output quoted.
- [ ] Tool output directories are not committed.

## Sources

- Stryker Mutator: https://stryker-mutator.io/docs/
- mutmut: https://mutmut.readthedocs.io
- cargo-mutants: https://mutants.rs
- PIT: https://pitest.org
