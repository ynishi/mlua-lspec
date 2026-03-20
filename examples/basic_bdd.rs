//! Basic BDD usage — describe/it/expect with assertions.
//!
//! Demonstrates the core testing workflow: write Lua tests,
//! run them from Rust, inspect structured results.

fn main() {
    let summary = mlua_lspec::run_tests(
        r#"
        local describe, it, expect = lust.describe, lust.it, lust.expect

        describe('string utilities', function()
            describe('upper', function()
                it('converts lowercase to uppercase', function()
                    expect(string.upper("hello")).to.equal("HELLO")
                end)

                it('leaves uppercase unchanged', function()
                    expect(string.upper("HELLO")).to.equal("HELLO")
                end)

                it('handles empty string', function()
                    expect(string.upper("")).to.equal("")
                end)
            end)

            describe('rep', function()
                it('repeats string n times', function()
                    expect(string.rep("ab", 3)).to.equal("ababab")
                end)

                it('returns empty for zero repeats', function()
                    expect(string.rep("x", 0)).to.equal("")
                end)
            end)

            describe('find', function()
                it('returns start index', function()
                    local start = string.find("hello world", "world")
                    expect(start).to.equal(7)
                end)

                it('returns nil for no match', function()
                    local result = string.find("hello", "xyz")
                    expect(result).to_not.exist()
                end)
            end)
        end)
    "#,
        "@basic_bdd.lua",
        &[],
    )
    .expect("test execution failed");

    println!(
        "Results: {} passed, {} failed",
        summary.passed, summary.failed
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
