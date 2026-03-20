# Changelog

## [Unreleased]

## [0.3.0] - 2026-03-21

### Changed

- **BREAKING**: `run_tests()` now takes a third argument `search_paths: &[&str]` to prepend directories to Lua's `package.path`. Pass `&[]` for previous behavior.

### Added

- `search_paths` support — allows `require` to resolve project-specific modules in test code
- **Mock test doubles** (`test_doubles.mock(fn?)`)
  - Expectation-based verification: `expect_call_count`, `expect_called_with`, `expect_never_called`
  - `verify()` checks all expectations, errors on unmet
  - `clear_expectations()` removes pending expectations
  - Spy-compatible: `call_count`, `call_args`, `was_called_with`, `returns`, `reset`
- **Fixture management** (`test_doubles.fixture()`)
  - Key/value data store for any Lua type (including tables)
  - `set`, `get`, `has`, `remove`, `keys`, `count`
  - `load_file(key, path)` loads file contents as string
  - `tmpdir(name)` creates temporary directories with auto-cleanup on GC
  - `cleanup()` for explicit resource disposal
- 19 integration tests for mock and fixture (total: 51)

## [0.1.0] - 2025-02-28

### Added

- BDD framework based on lust fork (`describe`, `it`, `expect`, `before`, `after`)
- Structured result collection (`TestSummary`, `TestResult`)
- Assertions: `equal`, `be`, `truthy`, `exist`, `fail`, `match`, `have`, `have_key`, `have_length`, `gt`, `gte`, `lt`, `lte`
- Negation via `to_not` chain
- Rust API: `run_tests`, `register`, `collect_results`
- **Spy** (`test_doubles.spy(fn?)`) — call recording with call-through
- **Stub** (`test_doubles.stub()`) — fixed return values
- **spy_on** (`test_doubles.spy_on(table, key)`) — method replacement with `revert()`
- 32 integration tests, 2 doc-tests
