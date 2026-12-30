// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, Val};

#[test]
fn shift_amount_wider_than_value() {
    let runtime = build_solidity(
        r#"contract C {
            function l(uint32 a, uint64 b) public pure returns (uint32) { return a << b; }
            function ur(uint32 a, uint64 b) public pure returns (uint32) { return a >> b; }
            function r(int32 a, uint64 b) public pure returns (int32) { return a >> b; }
            function l8(uint8 a, uint16 b) public pure returns (uint8) { return a << b; }
            function l_assign(uint32 a, uint64 b) public pure returns (uint32) { a <<= b; return a; }
            function r_assign(int32 a, uint64 b) public pure returns (int32) { a >>= b; return a; }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    let call = |f: &str, a: Val, b: Val| runtime.invoke_contract(addr, f, vec![a, b]);

    // The low 32 bits of the second amount are 0, and of the third are 1.
    let amounts = [1_u64, 1 << 32, (1 << 32) + 1];

    for (b, expected) in amounts.into_iter().zip([6_u32, 0, 0]) {
        for f in ["l", "l_assign"] {
            let res = call(f, 3_u32.into_val(env), b.into_val(env));
            assert_eq!(u32::from_val(env, &res), expected, "{f}(3, {b})");
        }
    }
    for (b, expected) in amounts.into_iter().zip([1_u32, 0, 0]) {
        let res = call("ur", 3_u32.into_val(env), b.into_val(env));
        assert_eq!(u32::from_val(env, &res), expected, "ur(3, {b})");
    }
    for (b, expected) in amounts.into_iter().zip([-3_i32, -1, -1]) {
        for f in ["r", "r_assign"] {
            let res = call(f, (-5_i32).into_val(env), b.into_val(env));
            assert_eq!(i32::from_val(env, &res), expected, "{f}(-5, {b})");
        }
    }
    for (b, expected) in [(1_u32, 6_u32), (8, 0), (256, 0), (257, 0)] {
        let res = call("l8", 3_u32.into_val(env), b.into_val(env));
        assert_eq!(u32::from_val(env, &res), expected, "l8(3, {b})");
    }
}

#[test]
fn unsigned_shift_amount_of_signed_value() {
    let runtime = build_solidity(
        r#"contract C {
            function r(uint8 b) public pure returns (int64) {
                int256 v = type(int256).min;
                return int64(v >> b);
            }
            function l(uint8 b) public pure returns (bool) {
                int256 v = 1;
                return v << b == int256(uint256(2) ** 200);
            }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    // 200 has the top bit of the uint8 set
    let res = runtime.invoke_contract(addr, "r", vec![200_u32.into_val(env)]);
    assert_eq!(i64::from_val(env, &res), -(1 << 55), "r(200)");
    let res = runtime.invoke_contract(addr, "r", vec![255_u32.into_val(env)]);
    assert_eq!(i64::from_val(env, &res), -1);
    let res = runtime.invoke_contract(addr, "l", vec![200_u32.into_val(env)]);
    assert!(bool::from_val(env, &res));
}
