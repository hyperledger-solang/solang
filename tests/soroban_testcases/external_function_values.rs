// SPDX-License-Identifier: Apache-2.0

use crate::compile_soroban;

// Calling through an external function value panicked in the Soroban encoder, because the
// value holds a selector and Soroban calls functions by name. It is now a compile error.

const ERROR: &str = "calling an external function value is not supported on Soroban";

fn assert_one_error_at(src: &str, at: &str) {
    let ns = compile_soroban(src);
    let errors = ns.diagnostics.errors();

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].message.starts_with(ERROR),
        "{}",
        errors[0].message
    );

    let start = src.find(at).unwrap();
    assert_eq!(errors[0].loc.start(), start);
}

#[test]
fn call_through_this_function_value() {
    assert_one_error_at(
        r#"contract C {
            function g(uint64 x) external pure returns (uint64) { return x + 1; }
            function f(uint64 x) public view returns (uint64) {
                function(uint64) external pure returns (uint64) p = this.g;
                return p(x);
            }
        }"#,
        "p(x)",
    );
}

#[test]
fn call_through_interface_function_value() {
    assert_one_error_at(
        r#"interface I { function g(uint64 x) external returns (uint64); }
        contract C {
            function f(I t, uint64 x) public returns (uint64) {
                function(uint64) external returns (uint64) p = t.g;
                return p(x);
            }
        }"#,
        "p(x)",
    );
}

#[test]
fn call_through_uninitialized_function_value() {
    assert_one_error_at(
        r#"contract C {
            function f() public pure returns (uint64) {
                function() external pure returns (uint64) p;
                return p();
            }
        }"#,
        "p()",
    );
}

#[test]
fn call_through_function_value_parameter() {
    assert_one_error_at(
        r#"library L {
            function h(function(uint64) external returns (uint64) p, uint64 x) internal returns (uint64) {
                return p(x);
            }
        }
        contract C {
            function g(uint64 x) external returns (uint64) { return x * 2; }
            function f(uint64 x) public returns (uint64) { return L.h(this.g, x); }
        }"#,
        "p(x)",
    );
}

#[test]
fn direct_calls_still_compile() {
    let ns = compile_soroban(
        r#"interface I { function g(uint64 x) external returns (uint64); }
        contract C {
            function f(I t, uint64 x) public returns (uint64) {
                return t.g(x);
            }
            function h(address t, uint64 x) public returns (bool ok) {
                (ok, ) = t.call(abi.encode("g", x));
            }
        }"#,
    );

    assert!(
        !ns.diagnostics.any_errors(),
        "{:?}",
        ns.diagnostics.errors()
    );
}
