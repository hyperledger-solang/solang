// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, Val};

/// The unused variable elimination keeps the side effects of the removed value. It used to run them
/// for both branches of a ternary, and for the right side of `&&` and `||` in any case.
#[test]
fn side_effects_in_conditional_operands() {
    let runtime = build_solidity(
        r#"
contract C {
    uint64 persistent n;
    uint64[] persistent arr;

    function add(uint64 v) internal returns (uint64) {
        n += v;
        return n;
    }

    function add_is(uint64 v, bool ret) internal returns (bool) {
        n += v;
        return ret;
    }

    function fail() internal returns (uint64) {
        revert("must not be called");
    }

    function name() internal returns (string memory) {
        n += 1;
        return "name";
    }

    function get() internal returns (uint64) {
        uint64 res = n;
        n = 0;
        return res;
    }

    function ternary(bool c) public returns (uint64) {
        uint64 x = c ? add(1) : add(10);
        return get();
    }

    function and(bool c) public returns (uint64) {
        bool x = c && add_is(1, true);
        return get();
    }

    function or(bool c) public returns (uint64) {
        bool x = c || add_is(1, true);
        return get();
    }

    // The left side is always evaluated
    function left_side(bool c) public returns (uint64) {
        bool x = add_is(1, c) && add_is(10, true);
        bool y = add_is(100, c) || add_is(1000, true);
        return get();
    }

    function condition(bool c) public returns (uint64) {
        uint64 x = add_is(1, c) ? add(10) : 0;
        return get();
    }

    function nested(bool c) public returns (uint64) {
        uint64 x = 1 + (c ? (n > 0 ? add(1) : add(10)) : (add_is(100, true) || add_is(1000, true)) ? add(10000) : 0);
        return get();
    }

    function assignment(bool c) public returns (uint64) {
        uint64 x;
        x = c ? (n = 1) : (n = 10);
        return get();
    }

    function revert_in_branch(bool c) public returns (uint64) {
        uint64 x = c ? add(1) : 0;
        uint64 y = c || !c ? 0 : fail();
        return get();
    }

    function push_and_pop(bool c) public returns (uint64) {
        arr = [uint64(1), 2, 3];
        uint64 x = c ? arr.pop() : arr.push();
        return uint64(arr.length);
    }

    function dynamic_type(bool c) public returns (uint64) {
        string memory s = c ? name() : "none";
        return get();
    }

    function function_argument(bool c) public returns (uint64) {
        uint64[] memory a = new uint64[](c ? add(1) : add(10));
        return get();
    }
}
        "#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for (name, if_true, if_false) in [
        ("ternary", 1u64, 10u64),
        ("and", 1, 0),
        ("or", 0, 1),
        ("left_side", 111, 1101),
        ("condition", 11, 1),
        ("nested", 10, 10100),
        ("assignment", 1, 10),
        ("revert_in_branch", 1, 0),
        ("push_and_pop", 2, 4),
        ("dynamic_type", 1, 0),
        ("function_argument", 1, 10),
    ] {
        for (condition, expected) in [(true, if_true), (false, if_false)] {
            let res: Val = runtime.invoke_contract(addr, name, vec![condition.into_val(env)]);
            assert_eq!(u64::from_val(env, &res), expected, "{name}({condition})");
        }
    }
}
