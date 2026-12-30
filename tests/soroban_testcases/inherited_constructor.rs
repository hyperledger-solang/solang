// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, Val};

/// Call each function and check the `uint64` it returns.
fn check(src: &str, expected: &[(&str, u64)]) {
    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();

    for (function, value) in expected {
        let res: Val = runtime.invoke_contract(addr, function, vec![]);
        assert_eq!(
            u64::from_val(&runtime.env, &res),
            *value,
            "wrong value from {function}()"
        );
    }
}

#[test]
fn base_constructor_runs_without_own_constructor() {
    check(
        r#"
        abstract contract Base {
            uint64 x;
            uint64 y = 5;

            constructor() {
                x = 42;
                y += 1;
            }
        }

        contract Derived is Base {
            uint64 z = 9;

            function get_x() public view returns (uint64) { return x; }
            function get_y() public view returns (uint64) { return y; }
            function get_z() public view returns (uint64) { return z; }
        }"#,
        // the storage initializers must run once, and before the constructor
        &[("get_x", 42), ("get_y", 6), ("get_z", 9)],
    );
}

#[test]
fn base_constructor_arguments_on_contract() {
    check(
        r#"
        abstract contract A {
            uint64 x;

            constructor(uint64 v) { x = v; }
        }

        abstract contract B is A(7) {
            uint64 y;

            constructor(uint64 v) { y = x * v; }
        }

        contract C is B(3) {
            function get_x() public view returns (uint64) { return x; }
            function get_y() public view returns (uint64) { return y; }
        }"#,
        &[("get_x", 7), ("get_y", 21)],
    );
}

#[test]
fn base_constructor_arguments_on_base_constructor() {
    check(
        r#"
        abstract contract A {
            uint64 x;

            constructor(uint64 v) { x = v; }
        }

        abstract contract B is A {
            constructor(uint64 v) A(v * 2) { x += 1; }
        }

        contract C is B(10) {
            function get_x() public view returns (uint64) { return x; }
        }"#,
        &[("get_x", 21)],
    );
}

#[test]
fn constructors_of_several_bases() {
    check(
        r#"
        abstract contract Counted {
            uint64 count;

            constructor() { count++; }
        }

        abstract contract A is Counted {
            uint64 a;

            constructor() { a = 1; }
        }

        abstract contract B is Counted {
            uint64 b;

            constructor() { b = 2; }
        }

        // has no constructor either
        abstract contract Middle is A, B {}

        contract C is Middle {
            function get_a() public view returns (uint64) { return a; }
            function get_b() public view returns (uint64) { return b; }
            // the shared base is constructed once
            function get_count() public view returns (uint64) { return count; }
        }"#,
        &[("get_a", 1), ("get_b", 2), ("get_count", 1)],
    );
}

#[test]
fn base_constructor_calls_overridden_function() {
    check(
        r#"
        abstract contract Base {
            uint64 x;

            constructor() { x = init(); }

            function init() internal virtual returns (uint64) { return 1; }
        }

        contract Derived is Base {
            function init() internal pure override returns (uint64) { return 99; }
            function get_x() public view returns (uint64) { return x; }
        }"#,
        &[("get_x", 99)],
    );
}

#[test]
fn own_constructor_still_runs_once() {
    check(
        r#"
        abstract contract Base {
            uint64 x;

            constructor() { x += 40; }
        }

        contract Derived is Base {
            constructor() { x += 2; }

            function get_x() public view returns (uint64) { return x; }
        }"#,
        &[("get_x", 42)],
    );
}

#[test]
#[should_panic(expected = "constructor invocation has failed")]
fn failing_base_constructor_fails_the_deployment() {
    build_solidity(
        r#"
        abstract contract Base {
            uint64 x;

            constructor(uint64 v) {
                require(v > 2, "too small");
                x = v;
            }
        }

        contract Derived is Base(1) {
            function get_x() public view returns (uint64) { return x; }
        }"#,
        |_| {},
    );
}
