//! Test doubles (spy/stub/mock) for isolating dependencies.
//!
//! Demonstrates how to use test_doubles to verify interactions
//! between Lua components without relying on real implementations.

fn main() {
    let summary = mlua_lspec::run_tests(
        r#"
        local describe, it, expect = lust.describe, lust.it, lust.expect

        -- ================================================================
        -- System under test: an event dispatcher
        -- ================================================================
        local function create_dispatcher()
            local handlers = {}
            return {
                on = function(self, event, handler)
                    handlers[event] = handlers[event] or {}
                    table.insert(handlers[event], handler)
                end,
                emit = function(self, event, data)
                    if handlers[event] then
                        for _, h in ipairs(handlers[event]) do
                            h(data)
                        end
                    end
                end,
                handler_count = function(self, event)
                    return handlers[event] and #handlers[event] or 0
                end,
            }
        end

        -- ================================================================
        -- Tests
        -- ================================================================

        describe('event dispatcher', function()

            describe('spy: verifying handler calls', function()
                it('calls registered handler on emit', function()
                    local d = create_dispatcher()
                    local handler = test_doubles.spy(function() end)

                    d:on("click", handler)
                    d:emit("click", { x = 10, y = 20 })

                    expect(handler:call_count()).to.equal(1)
                end)

                it('passes event data to handler', function()
                    local d = create_dispatcher()
                    local handler = test_doubles.spy(function() end)

                    d:on("click", handler)
                    d:emit("click", { x = 10, y = 20 })

                    -- was_called_with compares primitives; for tables, use call_args
                    local args = handler:call_args(1)
                    expect(args[1].x).to.equal(10)
                    expect(args[1].y).to.equal(20)
                end)

                it('calls multiple handlers in order', function()
                    local d = create_dispatcher()
                    local order = {}
                    local h1 = test_doubles.spy(function() table.insert(order, "first") end)
                    local h2 = test_doubles.spy(function() table.insert(order, "second") end)

                    d:on("click", h1)
                    d:on("click", h2)
                    d:emit("click", {})

                    expect(h1:call_count()).to.equal(1)
                    expect(h2:call_count()).to.equal(1)
                    expect(order).to.equal({"first", "second"})
                end)

                it('does not call handler for different event', function()
                    local d = create_dispatcher()
                    local handler = test_doubles.spy(function() end)

                    d:on("click", handler)
                    d:emit("hover", {})

                    expect(handler:call_count()).to.equal(0)
                end)
            end)

            describe('stub: faking external services', function()
                -- Simulate a module that calls an external API
                local function fetch_user(api_client, user_id)
                    local response = api_client.get("/users/" .. user_id)
                    if response.status == 200 then
                        return response.body
                    end
                    return nil, "not found"
                end

                it('returns user data on success', function()
                    local api = { get = test_doubles.stub() }
                    api.get:returns({ status = 200, body = { name = "Alice", id = 1 } })

                    local user = fetch_user(api, 1)

                    expect(user).to.exist()
                    expect(user.name).to.equal("Alice")
                    expect(api.get:call_count()).to.equal(1)
                end)

                it('returns nil on not found', function()
                    local api = { get = test_doubles.stub() }
                    api.get:returns({ status = 404, body = nil })

                    local user, err = fetch_user(api, 999)

                    expect(user).to_not.exist()
                    expect(err).to.equal("not found")
                end)
            end)

            describe('spy_on: intercepting existing methods', function()
                it('records calls to existing method', function()
                    local logger = {
                        messages = {},
                        log = function(self, msg)
                            table.insert(self.messages, msg)
                        end,
                    }

                    local spy = test_doubles.spy_on(logger, "log")

                    -- Call through the original object
                    logger.log(logger, "hello")
                    logger.log(logger, "world")

                    -- Spy recorded the calls
                    expect(spy:call_count()).to.equal(2)

                    -- Original still worked (call-through)
                    expect(#logger.messages).to.equal(2)
                end)

                it('reverts to original after test', function()
                    local calculator = {
                        add = function(a, b) return a + b end,
                    }

                    local spy = test_doubles.spy_on(calculator, "add")
                    calculator.add(1, 2)  -- recorded by spy
                    expect(spy:call_count()).to.equal(1)

                    spy:revert()

                    -- Now it's the original function again
                    local result = calculator.add(10, 20)
                    expect(result).to.equal(30)
                end)
            end)

            describe('spy as stub: switching behavior', function()
                it('spy can be converted to stub mid-test', function()
                    local counter = 0
                    local s = test_doubles.spy(function()
                        counter = counter + 1
                        return counter
                    end)

                    -- Initially calls through
                    expect(s()).to.equal(1)
                    expect(s()).to.equal(2)

                    -- Switch to stub behavior
                    s:returns(999)

                    -- Now returns fixed value
                    expect(s()).to.equal(999)
                    expect(s()).to.equal(999)

                    -- All 4 calls recorded
                    expect(s:call_count()).to.equal(4)
                end)
            end)
        end)
    "#,
        "@test_doubles.lua",
        &[],
    )
    .expect("test execution failed");

    println!(
        "{} passed, {} failed out of {} tests",
        summary.passed, summary.failed, summary.total
    );
    for test in &summary.tests {
        let icon = if test.passed { "PASS" } else { "FAIL" };
        println!("  [{icon}] {}: {}", test.suite, test.name);
        if let Some(ref err) = test.error {
            println!("         {err}");
        }
    }

    assert_eq!(summary.failed, 0, "all tests should pass");
}
