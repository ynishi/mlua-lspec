//! Mock test doubles with expectation-based verification.
//!
//! A mock extends spy functionality with declarative expectations
//! that are verified at the end of a test. Unlike spies (which only
//! record), mocks **assert** that specific call patterns occurred.
//!
//! ```lua
//! local m = test_doubles.mock(function(x) return x * 2 end)
//! m:expect_call_count(2)
//! m:expect_called_with(5)
//! m(5)
//! m(10)
//! m:verify()  -- passes: called 2 times, once with arg 5
//! ```
//!
//! # Expectation types
//!
//! | Method | Checks |
//! |--------|--------|
//! | `expect_call_count(n)` | Exactly `n` calls occurred |
//! | `expect_called_with(args...)` | At least one call matched `args` |
//! | `expect_never_called()` | Zero calls occurred |
//! | `verify()` | All expectations met (errors if not) |
//! | `clear_expectations()` | Remove all pending expectations |

use std::sync::{Arc, Mutex};

use mlua::prelude::*;

use crate::doubles::values_match;

// ── Helpers ───────────────────────────────────────────────────

/// Check whether any recorded call matches the expected argument list.
fn calls_contain_match(calls: &[Vec<LuaValue>], expected: &[LuaValue]) -> bool {
    calls.iter().any(|call| {
        call.len() == expected.len()
            && call
                .iter()
                .zip(expected.iter())
                .all(|(a, b)| values_match(a, b))
    })
}

// ── Expectations ──────────────────────────────────────────────

enum Expectation {
    CallCount(usize),
    CalledWith(Vec<LuaValue>),
    NeverCalled,
}

// ── State ─────────────────────────────────────────────────────

struct MockState {
    calls: Vec<Vec<LuaValue>>,
    return_values: Option<Vec<LuaValue>>,
    original: Option<LuaFunction>,
    call_through: bool,
    expectations: Vec<Expectation>,
}

// ── UserData ──────────────────────────────────────────────────

/// A mock test double exposed to Lua as `UserData`.
///
/// Created via `test_doubles.mock(fn?)`. Combines spy call-recording
/// with expectation-based verification.
pub(crate) struct LuaMock {
    state: Arc<Mutex<MockState>>,
}

impl LuaMock {
    fn new(original: Option<LuaFunction>) -> Self {
        let call_through = original.is_some();
        Self {
            state: Arc::new(Mutex::new(MockState {
                calls: Vec::new(),
                return_values: None,
                original,
                call_through,
                expectations: Vec::new(),
            })),
        }
    }

    fn lock(&self) -> LuaResult<std::sync::MutexGuard<'_, MockState>> {
        self.state
            .lock()
            .map_err(|e| LuaError::runtime(format!("mock state poisoned: {e}")))
    }
}

impl LuaUserData for LuaMock {
    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        // ── __call: record args, then delegate or stub ────────

        methods.add_meta_method(LuaMetaMethod::Call, |_, this, args: LuaMultiValue| {
            let args_vec: Vec<LuaValue> = args.into_vec();

            let mut state = this.lock()?;
            state.calls.push(args_vec.clone());

            if let Some(ref rv) = state.return_values {
                return Ok(LuaMultiValue::from_vec(rv.clone()));
            }

            if state.call_through {
                if let Some(ref original) = state.original {
                    let f = original.clone();
                    drop(state);
                    return f.call(LuaMultiValue::from_vec(args_vec));
                }
            }

            Ok(LuaMultiValue::new())
        });

        // ── __len: call count ─────────────────────────────────

        methods.add_meta_method(LuaMetaMethod::Len, |_, this, ()| {
            Ok(this.lock()?.calls.len())
        });

        // ── Spy-compatible inspection methods ─────────────────

        methods.add_method("call_count", |_, this, ()| Ok(this.lock()?.calls.len()));

        methods.add_method("call_args", |lua, this, n: usize| {
            let state = this.lock()?;
            let idx = n
                .checked_sub(1)
                .ok_or_else(|| LuaError::runtime("call index must be >= 1"))?;
            let call = state
                .calls
                .get(idx)
                .ok_or_else(|| LuaError::runtime(format!("no call at index {n}")))?;
            let table = lua.create_table()?;
            for (i, arg) in call.iter().enumerate() {
                table.set(i + 1, arg.clone())?;
            }
            Ok(table)
        });

        methods.add_method("was_called_with", |_, this, args: LuaMultiValue| {
            let expected: Vec<LuaValue> = args.into_vec();
            let state = this.lock()?;
            Ok(calls_contain_match(&state.calls, &expected))
        });

        // ── Spy-compatible mutation methods ───────────────────

        methods.add_method("returns", |_, this, args: LuaMultiValue| {
            let mut state = this.lock()?;
            state.return_values = Some(args.into_vec());
            state.call_through = false;
            Ok(())
        });

        methods.add_method("reset", |_, this, ()| {
            let mut state = this.lock()?;
            state.calls.clear();
            Ok(())
        });

        // ── Mock-specific: expectation declaration ────────────

        methods.add_method("expect_call_count", |_, this, n: usize| {
            this.lock()?.expectations.push(Expectation::CallCount(n));
            Ok(())
        });

        methods.add_method("expect_called_with", |_, this, args: LuaMultiValue| {
            this.lock()?
                .expectations
                .push(Expectation::CalledWith(args.into_vec()));
            Ok(())
        });

        methods.add_method("expect_never_called", |_, this, ()| {
            this.lock()?.expectations.push(Expectation::NeverCalled);
            Ok(())
        });

        methods.add_method("clear_expectations", |_, this, ()| {
            this.lock()?.expectations.clear();
            Ok(())
        });

        // ── Mock-specific: verification ───────────────────────

        methods.add_method("verify", |_, this, ()| {
            let state = this.lock()?;

            for exp in &state.expectations {
                match exp {
                    Expectation::CallCount(n) => {
                        let actual = state.calls.len();
                        if actual != *n {
                            return Err(LuaError::runtime(format!(
                                "mock verify failed: expected {n} call(s), got {actual}"
                            )));
                        }
                    }
                    Expectation::CalledWith(expected) => {
                        if !calls_contain_match(&state.calls, expected) {
                            return Err(LuaError::runtime(
                                "mock verify failed: expected call with specified arguments not found",
                            ));
                        }
                    }
                    Expectation::NeverCalled => {
                        let actual = state.calls.len();
                        if actual > 0 {
                            return Err(LuaError::runtime(format!(
                                "mock verify failed: expected no calls, got {actual}"
                            )));
                        }
                    }
                }
            }

            Ok(())
        });
    }
}

// ── Registration ──────────────────────────────────────────────

/// Register `test_doubles.mock(fn?)` into the given doubles table.
pub(crate) fn register(lua: &Lua, doubles: &LuaTable) -> LuaResult<()> {
    doubles.set(
        "mock",
        lua.create_function(|_, func: Option<LuaFunction>| Ok(LuaMock::new(func)))?,
    )?;
    Ok(())
}
