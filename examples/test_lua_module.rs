//! Testing a Lua module loaded into an existing VM.
//!
//! Demonstrates the pattern used in orcs-cli: register the
//! framework on a pre-existing Lua VM that already has custom
//! globals, then run tests against those globals.

use mlua::prelude::*;

/// Simulates an application that exposes Rust APIs to Lua.
fn setup_app_globals(lua: &Lua) -> LuaResult<()> {
    let app = lua.create_table()?;

    // app.add(a, b) -> number
    app.set(
        "add",
        lua.create_function(|_, (a, b): (f64, f64)| Ok(a + b))?,
    )?;

    // app.greet(name) -> string
    app.set(
        "greet",
        lua.create_function(|_, name: String| Ok(format!("Hello, {name}!")))?,
    )?;

    // app.validate_email(email) -> bool
    app.set(
        "validate_email",
        lua.create_function(|_, email: String| Ok(email.contains('@') && email.contains('.')))?,
    )?;

    // app.config -> table
    let config = lua.create_table()?;
    config.set("max_retries", 3)?;
    config.set("timeout_ms", 5000)?;
    config.set("debug", false)?;
    app.set("config", config)?;

    lua.globals().set("app", app)?;
    Ok(())
}

fn main() {
    let lua = Lua::new();

    // 1. Set up application globals
    setup_app_globals(&lua).expect("failed to set up app globals");

    // 2. Register mlua-lspec
    mlua_lspec::register(&lua).expect("failed to register lspec");
    mlua_lspec::register_doubles(&lua).expect("failed to register doubles");

    // 3. Run tests against the app API
    lua.load(
        r#"
        local describe, it, expect = lust.describe, lust.it, lust.expect

        describe('app', function()

            describe('add', function()
                it('adds two positive numbers', function()
                    expect(app.add(2, 3)).to.equal(5)
                end)

                it('handles negative numbers', function()
                    expect(app.add(-1, 1)).to.equal(0)
                end)

                it('handles floating point', function()
                    expect(app.add(0.1, 0.2)).to.equal(0.3, 1e-10)
                end)
            end)

            describe('greet', function()
                it('creates greeting message', function()
                    expect(app.greet("World")).to.equal("Hello, World!")
                end)

                it('handles empty name', function()
                    expect(app.greet("")).to.equal("Hello, !")
                end)
            end)

            describe('validate_email', function()
                it('accepts valid email', function()
                    expect(app.validate_email("user@example.com")).to.be.truthy()
                end)

                it('rejects missing @', function()
                    expect(app.validate_email("userexample.com")).to_not.be.truthy()
                end)

                it('rejects missing dot', function()
                    expect(app.validate_email("user@examplecom")).to_not.be.truthy()
                end)
            end)

            describe('config', function()
                it('has expected defaults', function()
                    expect(app.config.max_retries).to.equal(3)
                    expect(app.config.timeout_ms).to.equal(5000)
                    expect(app.config.debug).to_not.be.truthy()
                end)
            end)
        end)
    "#,
    )
    .exec()
    .expect("test execution failed");

    let summary = mlua_lspec::collect_results(&lua).expect("failed to collect results");

    println!(
        "{} passed, {} failed out of {} tests",
        summary.passed, summary.failed, summary.total
    );

    assert_eq!(summary.failed, 0, "all tests should pass");
}
