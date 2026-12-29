// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, compile_soroban};
use soroban_sdk::{FromVal, Val};

/// Every constructor appends one digit to `order`.
const BASE: &str = r#"
    abstract contract Log {
        uint64 order;

        function log(uint64 digit) internal returns (uint64) {
            order = order * 10 + digit;
            return digit;
        }
    }"#;

fn check(contracts: &str, expected: u64) {
    let runtime = build_solidity(&format!("{BASE}{contracts}"), |_| {});
    let addr = runtime.contracts.last().unwrap();
    let res: Val = runtime.invoke_contract(addr, "get", vec![]);

    assert_eq!(u64::from_val(&runtime.env, &res), expected);
}

#[test]
fn constructors_run_in_the_order_of_the_base_list() {
    check(
        r#"
        abstract contract A is Log { constructor() { log(1); } }
        abstract contract B is Log { constructor() { log(2); } }
        abstract contract C is Log { constructor() { log(3); } }

        contract D is A, B, C {
            constructor() { log(4); }

            function get() public view returns (uint64) { return order; }
        }"#,
        1234,
    );
}

#[test]
fn order_of_the_arguments_does_not_matter() {
    check(
        r#"
        abstract contract A is Log { constructor(uint64 v) { log(v); } }
        abstract contract B is Log { constructor(uint64 v) { log(v); } }

        contract C is A, B {
            constructor() B(2) A(1) { log(3); }

            function get() public view returns (uint64) { return order; }
        }"#,
        123,
    );
}

#[test]
fn state_variables_are_initialized_in_the_same_order() {
    check(
        r#"
        abstract contract A is Log { uint64 a = log(1); }
        abstract contract B is Log { uint64 b = log(2); }

        contract C is A, B {
            uint64 c = log(3);

            constructor() {}

            function get() public view returns (uint64) { return order; }
        }"#,
        123,
    );
}

#[test]
fn shared_bases() {
    check(
        r#"
        abstract contract A is Log { constructor() { log(1); } }
        abstract contract B is A { constructor() { log(2); } }
        abstract contract C is A { constructor() { log(3); } }
        abstract contract D is B, C { constructor() { log(4); } }
        abstract contract E is C { constructor() { log(5); } }

        contract F is D, E {
            constructor() { log(6); }

            function get() public view returns (uint64) { return order; }
        }"#,
        123456,
    );
}

/// `D` lists `A` before `C`, but `C` lists `B` before `A`, so `B` has to be the first one.
#[test]
fn base_with_another_order_of_the_same_bases() {
    check(
        r#"
        abstract contract A is Log { constructor() { log(1); } }
        abstract contract B is Log { constructor() { log(2); } }
        abstract contract C is B, A { constructor() { log(3); } }

        contract D is A, C {
            constructor() { log(4); }

            function get() public view returns (uint64) { return order; }
        }"#,
        2134,
    );
}

#[test]
fn super_is_the_last_base() {
    check(
        r#"
        abstract contract A is Log { function f() internal virtual { log(1); } }
        abstract contract B is Log { function f() internal virtual { log(2); } }

        contract C is A, B {
            function f() internal override(A, B) { log(3); }

            function get() public returns (uint64) {
                super.f();
                return order;
            }
        }"#,
        2,
    );
}

#[test]
fn impossible_order_is_an_error() {
    let ns = compile_soroban(
        r#"
        contract X { function a() public pure {} }
        contract A is X { function b() public pure {} }
        contract C is A, X { function c() public pure {} }"#,
    );

    assert_eq!(
        ns.diagnostics.first_error(),
        "the base contracts of 'C' cannot be ordered, they must be listed from most base-like to most derived"
    );
}
