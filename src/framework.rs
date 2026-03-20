use mlua::prelude::*;

use crate::types::{TestResult, TestSummary};

const LUST_LUA: &str = include_str!("../lua/lust.lua");

/// Register the lust test framework into the given Lua VM.
///
/// After this call, `lust` is available as a global table with
/// `describe`, `it`, `expect`, `before`, `after`, `spy`, and
/// `get_results`.
pub fn register(lua: &Lua) -> LuaResult<()> {
    let lust: LuaTable = lua.load(LUST_LUA).set_name("lust.lua").eval()?;
    lua.globals().set("lust", lust)?;
    Ok(())
}

/// Collect structured test results from the lust framework.
///
/// Call this after all `describe`/`it` blocks have executed.
pub fn collect_results(lua: &Lua) -> LuaResult<TestSummary> {
    let lust: LuaTable = lua.globals().get("lust")?;
    let get_results: LuaFunction = lust.get("get_results")?;
    let results: LuaTable = get_results.call(())?;

    let passed: usize = results.get("passed")?;
    let failed: usize = results.get("failed")?;
    let total: usize = results.get("total")?;

    let tests_table: LuaTable = results.get("tests")?;
    let mut tests = Vec::with_capacity(total);

    for pair in tests_table.pairs::<usize, LuaTable>() {
        let (_, t) = pair?;
        tests.push(TestResult {
            suite: t.get::<String>("suite")?,
            name: t.get::<String>("name")?,
            passed: t.get::<bool>("passed")?,
            error: t.get::<Option<String>>("error")?,
        });
    }

    Ok(TestSummary {
        passed,
        failed,
        total,
        tests,
    })
}

/// Prepend entries to Lua's `package.path` so that `require` can find
/// modules in project-specific directories.
///
/// For each directory in `search_paths`, two patterns are added:
/// `<dir>/?.lua` and `<dir>/?/init.lua`.
fn prepend_search_paths(lua: &Lua, search_paths: &[&str]) -> Result<(), String> {
    if search_paths.is_empty() {
        return Ok(());
    }
    let package: LuaTable = lua
        .globals()
        .get("package")
        .map_err(|e| format!("Failed to get package table: {e}"))?;
    let current: String = package
        .get("path")
        .map_err(|e| format!("Failed to get package.path: {e}"))?;

    let mut prefix = String::new();
    for dir in search_paths {
        let dir = dir.trim_end_matches('/');
        prefix.push_str(dir);
        prefix.push_str("/?.lua;");
        prefix.push_str(dir);
        prefix.push_str("/?/init.lua;");
    }
    prefix.push_str(&current);

    package
        .set("path", prefix)
        .map_err(|e| format!("Failed to set package.path: {e}"))?;
    Ok(())
}

/// Run Lua test code with the lust framework pre-loaded.
///
/// Creates a fresh Lua VM, registers lust and test doubles,
/// executes `code`, and returns the structured test summary.
///
/// `search_paths` is prepended to `package.path` so that
/// `require` can resolve project-specific modules.  Pass `&[]`
/// when no extra paths are needed.
///
/// Lua's `print` is replaced with a no-op to prevent stdout
/// pollution.  Callers who need console output should use
/// [`register`] on their own `Lua` instance where `print`
/// remains intact.
pub fn run_tests(
    code: &str,
    chunk_name: &str,
    search_paths: &[&str],
) -> Result<TestSummary, String> {
    let lua = Lua::new();

    register(&lua).map_err(|e| format!("Failed to register test framework: {e}"))?;
    crate::doubles::register(&lua).map_err(|e| format!("Failed to register test doubles: {e}"))?;

    prepend_search_paths(&lua, search_paths)?;

    // Suppress lust's print() output so that callers using stdio
    // transports (e.g. MCP servers) are not polluted.
    lua.globals()
        .set(
            "print",
            lua.create_function(|_, _: mlua::Variadic<LuaValue>| Ok(()))
                .map_err(|e| format!("Failed to override print: {e}"))?,
        )
        .map_err(|e| format!("Failed to override print: {e}"))?;

    lua.load(code)
        .set_name(chunk_name)
        .exec()
        .map_err(|e| format!("Test execution error: {e}"))?;

    collect_results(&lua).map_err(|e| format!("Failed to collect results: {e}"))
}
