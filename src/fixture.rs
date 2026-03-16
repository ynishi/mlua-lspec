//! Test fixtures — managed test data and temporary resources.
//!
//! Provides a Rust-backed key/value store for test data and
//! automatic temporary directory management with cleanup.
//!
//! ```lua
//! local fix = test_doubles.fixture()
//!
//! -- In-memory data
//! fix:set("user", { name = "alice", age = 30 })
//! fix:get("user").name  -- "alice"
//! fix:has("user")       -- true
//!
//! -- Temporary directories (auto-cleaned on GC or cleanup())
//! local dir = fix:tmpdir("work")
//! -- dir = "/tmp/lspec-work-12345-0"
//!
//! -- File loading
//! fix:load_file("config", "path/to/config.txt")
//! fix:get("config")  -- file contents as string
//!
//! -- Explicit cleanup (also happens on GC)
//! fix:cleanup()
//! ```

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use mlua::prelude::*;

static TMPDIR_COUNTER: AtomicU64 = AtomicU64::new(0);

// ── State ─────────────────────────────────────────────────────

struct FixtureState {
    data: HashMap<String, LuaValue>,
    temp_dirs: Vec<(String, PathBuf)>,
}

impl FixtureState {
    fn cleanup_dirs(&mut self) {
        for (_, path) in self.temp_dirs.drain(..) {
            let _ = std::fs::remove_dir_all(&path);
        }
    }
}

// ── UserData ──────────────────────────────────────────────────

/// A fixture store exposed to Lua as `UserData`.
///
/// Created via `test_doubles.fixture()`. Holds key/value data
/// and manages temporary directories with automatic cleanup.
pub(crate) struct LuaFixture {
    state: Arc<Mutex<FixtureState>>,
}

impl LuaFixture {
    fn new() -> Self {
        Self {
            state: Arc::new(Mutex::new(FixtureState {
                data: HashMap::new(),
                temp_dirs: Vec::new(),
            })),
        }
    }

    fn lock(&self) -> LuaResult<std::sync::MutexGuard<'_, FixtureState>> {
        self.state
            .lock()
            .map_err(|e| LuaError::runtime(format!("fixture state poisoned: {e}")))
    }
}

impl Drop for LuaFixture {
    fn drop(&mut self) {
        if let Ok(mut state) = self.state.lock() {
            state.cleanup_dirs();
        }
    }
}

impl LuaUserData for LuaFixture {
    fn add_methods<M: LuaUserDataMethods<Self>>(methods: &mut M) {
        // ── Data: set/get/has/remove ──────────────────────────

        methods.add_method("set", |_, this, (key, value): (String, LuaValue)| {
            this.lock()?.data.insert(key, value);
            Ok(())
        });

        methods.add_method("get", |_, this, key: String| {
            let state = this.lock()?;
            Ok(state.data.get(&key).cloned().unwrap_or(LuaValue::Nil))
        });

        methods.add_method("has", |_, this, key: String| {
            Ok(this.lock()?.data.contains_key(&key))
        });

        methods.add_method("remove", |_, this, key: String| {
            Ok(this.lock()?.data.remove(&key).unwrap_or(LuaValue::Nil))
        });

        methods.add_method("keys", |lua, this, ()| {
            let state = this.lock()?;
            let table = lua.create_table()?;
            for (i, key) in state.data.keys().enumerate() {
                table.set(i + 1, key.as_str())?;
            }
            Ok(table)
        });

        methods.add_method("count", |_, this, ()| Ok(this.lock()?.data.len()));

        // ── File loading ──────────────────────────────────────

        methods.add_method("load_file", |lua, this, (key, path): (String, String)| {
            let content = std::fs::read_to_string(&path)
                .map_err(|e| LuaError::runtime(format!("fixture: failed to read '{path}': {e}")))?;
            let lua_str = lua.create_string(&content)?;
            this.lock()?.data.insert(key, LuaValue::String(lua_str));
            Ok(())
        });

        // ── Temporary directories ─────────────────────────────

        methods.add_method("tmpdir", |_, this, name: String| {
            let n = TMPDIR_COUNTER.fetch_add(1, Ordering::Relaxed);
            let dir = std::env::temp_dir().join(format!("lspec-{name}-{}-{n}", std::process::id()));
            std::fs::create_dir_all(&dir).map_err(|e| {
                LuaError::runtime(format!("fixture: failed to create tmpdir '{name}': {e}"))
            })?;
            let path_str = dir.to_string_lossy().to_string();
            this.lock()?.temp_dirs.push((name, dir));
            Ok(path_str)
        });

        // ── Cleanup ───────────────────────────────────────────

        methods.add_method("cleanup", |_, this, ()| {
            let mut state = this.lock()?;
            state.cleanup_dirs();
            state.data.clear();
            Ok(())
        });
    }
}

// ── Registration ──────────────────────────────────────────────

/// Register `test_doubles.fixture()` into the given doubles table.
pub(crate) fn register(lua: &Lua, doubles: &LuaTable) -> LuaResult<()> {
    doubles.set(
        "fixture",
        lua.create_function(|_, ()| Ok(LuaFixture::new()))?,
    )?;
    Ok(())
}
