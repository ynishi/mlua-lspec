//! Component testing pattern — testing Lua "components" that
//! follow a request/response protocol.
//!
//! Mirrors the pattern used in orcs-cli where Lua components
//! expose `on_request` / `on_signal` handlers.

use mlua::prelude::*;

fn main() {
    let lua = Lua::new();
    mlua_lspec::register(&lua).expect("register lspec");
    mlua_lspec::register_doubles(&lua).expect("register doubles");

    lua.load(
        r#"
        local describe, it, expect = lust.describe, lust.it, lust.expect

        -- ================================================================
        -- Component definition (the code under test)
        -- ================================================================
        local function create_counter_component()
            local count = 0
            return {
                id = "counter",

                on_request = function(req)
                    if req.operation == "increment" then
                        count = count + (req.payload.amount or 1)
                        return { success = true, data = { count = count } }
                    elseif req.operation == "get" then
                        return { success = true, data = { count = count } }
                    elseif req.operation == "reset" then
                        count = 0
                        return { success = true, data = { count = 0 } }
                    end
                    return { success = false, error = "unknown: " .. req.operation }
                end,

                on_signal = function(sig)
                    if sig == "stop" then
                        count = 0
                        return "stopped"
                    end
                    return "ignored"
                end,
            }
        end

        -- ================================================================
        -- Minimal harness for request/signal simulation
        -- ================================================================
        local function create_harness(component_fn)
            local comp = component_fn()
            return {
                request = function(self, operation, payload)
                    local resp = comp.on_request({
                        operation = operation,
                        payload = payload or {},
                    })
                    if resp.success then
                        return resp.data
                    end
                    error(resp.error)
                end,
                signal = function(self, kind)
                    return comp.on_signal(kind)
                end,
                id = function(self)
                    return comp.id
                end,
            }
        end

        -- ================================================================
        -- Tests
        -- ================================================================

        describe('counter component', function()
            local h

            lust.before(function()
                h = create_harness(create_counter_component)
            end)

            describe('identity', function()
                it('has correct id', function()
                    expect(h:id()).to.equal("counter")
                end)
            end)

            describe('increment', function()
                it('increments by 1 by default', function()
                    local result = h:request("increment")
                    expect(result.count).to.equal(1)
                end)

                it('increments by custom amount', function()
                    local result = h:request("increment", { amount = 5 })
                    expect(result.count).to.equal(5)
                end)

                it('accumulates across calls', function()
                    h:request("increment")
                    h:request("increment")
                    h:request("increment")
                    local result = h:request("get")
                    expect(result.count).to.equal(3)
                end)
            end)

            describe('reset', function()
                it('resets count to zero', function()
                    h:request("increment")
                    h:request("increment")
                    h:request("reset")
                    local result = h:request("get")
                    expect(result.count).to.equal(0)
                end)
            end)

            describe('error handling', function()
                it('rejects unknown operations', function()
                    expect(function()
                        h:request("unknown_op")
                    end).to.fail.with("unknown")
                end)
            end)

            describe('signals', function()
                it('stop signal resets state', function()
                    h:request("increment")
                    h:request("increment")
                    local response = h:signal("stop")
                    expect(response).to.equal("stopped")

                    local result = h:request("get")
                    expect(result.count).to.equal(0)
                end)

                it('unknown signal is ignored', function()
                    local response = h:signal("unknown")
                    expect(response).to.equal("ignored")
                end)
            end)
        end)
    "#,
    )
    .exec()
    .expect("test execution failed");

    let summary = mlua_lspec::collect_results(&lua).expect("collect results");

    println!(
        "{} passed, {} failed out of {} tests",
        summary.passed, summary.failed, summary.total
    );
    for test in &summary.tests {
        let icon = if test.passed { "PASS" } else { "FAIL" };
        println!("  [{icon}] {}: {}", test.suite, test.name);
    }

    assert_eq!(summary.failed, 0, "all tests should pass");
}
