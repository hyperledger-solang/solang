// SPDX-License-Identifier: Apache-2.0

use crate::compile_soroban;

// An event field whose type contains a function type panicked in the Soroban encoder when
// the event was emitted, because a function value has no Soroban host value. It is now a
// compile error at the field.

const ERROR: &str =
    "cannot be emitted on Soroban, because a function value has no Soroban host value";

fn assert_one_error_at(src: &str, at: &str) {
    let ns = compile_soroban(src);
    let errors = ns.diagnostics.errors();

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0].message.contains(ERROR), "{}", errors[0].message);

    let start = src.find(at).unwrap();
    assert_eq!(errors[0].loc.start(), start);
}

#[test]
fn indexed_function_field() {
    assert_one_error_at(
        r#"contract C {
            event E(function() external indexed f);
            function g() external {}
            function h() public { emit E(this.g); }
        }"#,
        "function() external indexed f",
    );
}

#[test]
fn function_data_field() {
    assert_one_error_at(
        r#"contract C {
            event E(uint64 a, function(uint64) external returns (uint64) f);
            function g(uint64 x) external pure returns (uint64) { return x; }
            function h() public { emit E(1, this.g); }
        }"#,
        "function(uint64) external returns (uint64) f",
    );
}

#[test]
fn struct_with_function_field() {
    assert_one_error_at(
        r#"struct S { uint64 a; function() external f; }
        contract C {
            event E(S s);
        }"#,
        "S s",
    );
}

#[test]
fn array_of_functions_field() {
    assert_one_error_at(
        r#"contract C {
            event E(function() internal[] fs);
        }"#,
        "function() internal[] fs",
    );
}

#[test]
fn other_event_fields_still_compile() {
    let ns = compile_soroban(
        r#"struct P { uint64 x; string label; }
        contract C {
            event E(uint64 indexed a, string b, P p, address[] who);
            function h(address o) public {
                address[] memory who = new address[](1);
                who[0] = o;
                emit E(1, "x", P(2, "y"), who);
            }
        }"#,
    );

    assert!(
        !ns.diagnostics.any_errors(),
        "{:?}",
        ns.diagnostics.errors()
    );
}
