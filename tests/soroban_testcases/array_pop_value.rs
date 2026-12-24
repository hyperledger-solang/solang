// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

/// The variable assigned by `pop()` must not be replaced with a constant or an expression which
/// was evaluated before.
#[test]
fn value_of_pop_is_not_folded() {
    let runtime = build_solidity(
        r#"contract C {
    function pop_if(bool c) public returns (uint32) {
        uint32[] memory arr = new uint32[](2);
        arr[1] = 42;
        uint32 x = 5;
        if (c) {
            x = arr.pop();
        }
        return x;
    }

    function self_assignment(uint32 a) public returns (uint32) {
        uint32 y = 5;
        if (a > 1) {
            y = a;
            y = y;
        }
        return y;
    }
}"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "pop_if", vec![true.into_val(env)]);
    assert_eq!(u32::from_val(env, &res), 42);

    let res = runtime.invoke_contract(addr, "pop_if", vec![false.into_val(env)]);
    assert_eq!(u32::from_val(env, &res), 5);

    for (a, expected) in [(7_u32, 7_u32), (0, 5)] {
        let res = runtime.invoke_contract(addr, "self_assignment", vec![a.into_val(env)]);
        assert_eq!(u32::from_val(env, &res), expected, "self_assignment({a})");
    }
}
