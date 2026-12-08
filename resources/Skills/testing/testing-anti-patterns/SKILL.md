---
name: testing-anti-patterns
description: "Use when writing or reviewing tests that use mocks, snapshots or test helpers. Catches tests that check mocks, test-only prod code and false greens."
version: 1.0.0
author: Tensile (adapted from obra/superpowers)
license: MIT
category: testing
metadata:
  tensile:
    tags: [testing, mocks, test-doubles, snapshots, code-review, anti-patterns]
    related_skills: [test-driven-development, unit-and-integration-testing, mutation-testing, flaky-test-triage]
---

# Testing Anti-Patterns

## Overview

A test suite can be large, green and nearly worthless. The usual causes are
tests that verify the mocks rather than the code, production code bent out of
shape to make tests easy, and assertions so loose or so broad that nothing
real is checked.

**Core principle:** test what the code does, not what the mocks do.

Use this as a checklist while writing tests and when reviewing a diff that adds
tests (including your own). Following `test-driven-development` strictly
prevents most of these: a test you watched fail against real code is hard to fake.

## When to Use

- Before adding a mock, stub, spy or patch.
- When you are tempted to add a method or flag to production code "for tests".
- When reviewing tests that pass but you are not sure they prove anything.
- When a snapshot file is changing in a diff.
- When a bug reached production despite "full coverage".

## The anti-patterns

### 1. Testing the mock instead of the behaviour

```ts
// Bad: asserts the mock exists; passes even if Page renders nothing useful
vi.mock('./Sidebar', () => ({ Sidebar: () => <div data-testid="sidebar-mock" /> }));
it('renders sidebar', () => {
  render(<Page />);
  expect(screen.getByTestId('sidebar-mock')).toBeInTheDocument();
});

// Better: render the real Sidebar, assert what the user gets
it('shows navigation links', () => {
  render(<Page />);
  expect(screen.getByRole('navigation')).toBeInTheDocument();
  expect(screen.getByRole('link', { name: 'Settings' })).toBeInTheDocument();
});
```

Gate question: "If I deleted the real implementation, would this test fail?"
If not, it is testing the mock. Remove the mock or assert on real output.

The same smell in Python: `mock_repo.save.assert_called_once()` as the only
assertion, when what matters is that the record can be read back.

### 2. Test-only methods in production code

```python
# Bad: production class grows a method only tests call
class Session:
    def _reset_for_tests(self): ...
    def destroy(self): ...   # tests use this, prod never does
```

Risks: it ships, someone calls it in production, and it couples the class to
its tests. Fix: put cleanup in test utilities or fixtures, inject dependencies
(clock, storage, HTTP client) through constructors, or test through the public
API. A `#[cfg(test)]` helper in Rust is fine because it does not ship.

Gate question: "Is this only used by tests?" If yes, move it to test code.

### 3. Mocking without understanding the dependency

```python
# Bad: mocked away the side effect the test depends on
@patch("app.config.write_config")      # also writes the marker file read below
def test_detects_duplicate_server(_):
    add_server(cfg)
    with pytest.raises(DuplicateError):
        add_server(cfg)                 # never raises: marker was never written
```

Before mocking, read what the real method does and which side effects later
steps rely on. Run the test with the real implementation first. Then mock at
the lowest slow or external layer (the network call), not the high-level method
your test depends on.

Gate question: "What side effects does the real thing have, and does this test need any of them?"

### 4. Incomplete mocks

```ts
// Bad: only the fields this test reads today
const user = { id: 1, name: 'Ada' } as User;
// Prod code later reads user.settings.locale and crashes in production,
// while every test still passes.
```

Mock data must have the full shape of the real thing. Use typed factories that
build complete objects (`buildUser({ name: 'Ada' })`), generate from the
OpenAPI or JSON schema, or record a real response. In TypeScript, avoid
`as Type` casts on partial objects; `satisfies` or a factory catches the gap.

### 5. Over-snapshotting

```ts
expect(render(<Dashboard />).container).toMatchSnapshot();  // 900-line file
```

Large snapshots get regenerated without being read, so they assert "whatever it
did last time", including bugs. Use explicit assertions for the behaviour you
care about. Keep snapshots small, focused (one serialised value, an error
message, a CLI help text) and inline where possible (`toMatchInlineSnapshot`,
`insta` in Rust, `syrupy` in Python). Review every snapshot diff as you would code.

### 6. Assertions that cannot fail

```python
def test_parse():
    result = parse(data)
    assert result            # any non-empty value passes
    assert result is not None
```

Assert specific values. Watch for tests with no assertion at all, async tests
whose promise is not awaited (the assertion runs after the test ends), and
`try/except` blocks in tests that swallow the failure.

```ts
it('rejects bad input', () => {
  expect(parse('x')).rejects.toThrow();   // missing await: always passes
});
```

### 7. Testing implementation details

Asserting call order between private helpers, internal state, CSS class names
or the exact SQL string. These break on every refactor and miss real bugs.
Test inputs and observable outputs.

### 8. Over-mocked integration tests

If a so-called integration test mocks the database, the HTTP client and the
queue, it is a unit test of glue code. Run real dependencies in containers
(`unit-and-integration-testing`) and mock only what you do not control.

### 9. Tests written after the fact, never seen failing

A test written after the code and only ever seen green may not exercise the
code path at all. Prove it: break the code on purpose (or revert the fix) and
watch the test fail, then restore. `mutation-testing` automates this check.

## Review procedure

For each test in the diff:

1. Read the name. Does it describe a behaviour a user or caller cares about?
2. Find the assertion. Would it fail if the behaviour broke? Would it survive a refactor?
3. List every mock. For each one: is it at a boundary we do not own? Is its data complete? Does the test rely on a side effect the mock removed?
4. Search production code for names containing `test`, `mock`, `forTesting`, `reset`. Anything only tests call?
5. Check snapshots: size, and whether the diff was actually reviewed.
6. Break the code under test briefly and run the test. It must go red.

## Red flags

- A mock setup longer than the test body.
- `expect(mock).toHaveBeenCalled()` as the only assertion.
- `data-testid="*-mock"` in assertions.
- `as any` / `as User` on test data.
- Snapshot files over ~100 lines, or `-u` run without reading the diff.
- A "fix" that changed only the test to make it pass.

## Verification checklist

- [ ] Every new test was observed failing against broken or missing code.
- [ ] No test's only assertion is on a mock's existence or call count (unless the call is the behaviour).
- [ ] No production code exists solely for tests.
- [ ] Mock and fixture data match the full real shape.
- [ ] Snapshots are small and their diffs were read.
- [ ] Tests were run and the real output is shown; nothing is claimed as passing without it.

## Attribution

Anti-patterns 1-4 and the gate questions are adapted from the
`testing-anti-patterns` material in https://github.com/obra/superpowers
(MIT License, Copyright (c) 2025 Jesse Vincent). Text and examples rewritten
and extended for Tensile.
