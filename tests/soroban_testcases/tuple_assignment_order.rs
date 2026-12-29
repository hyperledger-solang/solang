// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, Val};

#[test]
fn tuple_assignment_assigns_lhs_right_to_left() {
    let src = r#"
        contract C {
            uint64 persistent x;
            uint64 persistent y;
            uint64 persistent z;

            function set(uint64 v) public returns (uint64) {
                x = v;
                return v;
            }

            function dup_storage() public returns (uint64, uint64) {
                (y, y, y) = (set(1), set(2), set(3));
                return (x, y);
            }

            function dup_interleaved() public returns (uint64, uint64, uint64) {
                (y, z, y) = (set(10), set(20), set(30));
                return (x, y, z);
            }

            function dup_local() public pure returns (uint64) {
                uint64 a = 0;
                (a, a) = (10, 20);
                return a;
            }

            function dup_ternary(bool cond) public pure returns (uint64) {
                uint64 a = 0;
                (a, a) = cond ? (1, 2) : (3, 4);
                return a;
            }

            function swap_locals(uint64 a, uint64 b) public pure returns (uint64, uint64) {
                (a, b) = (b, a);
                return (a, b);
            }

            function pair() internal pure returns (uint64, uint64) {
                return (7, 9);
            }

            function dup_from_call() public returns (uint64) {
                (y, y) = pair();
                return y;
            }
        }
    "#;

    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "dup_storage", vec![]);
    assert_eq!(<(u64, u64)>::from_val(env, &res), (3, 1));

    let res = runtime.invoke_contract(addr, "dup_interleaved", vec![]);
    assert_eq!(<(u64, u64, u64)>::from_val(env, &res), (30, 10, 20));

    let res = runtime.invoke_contract(addr, "dup_local", vec![]);
    let expected: Val = 10_u64.into_val(env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "dup_ternary", vec![true.into_val(env)]);
    let expected: Val = 1_u64.into_val(env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "dup_ternary", vec![false.into_val(env)]);
    let expected: Val = 3_u64.into_val(env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(
        addr,
        "swap_locals",
        vec![4_u64.into_val(env), 8_u64.into_val(env)],
    );
    assert_eq!(<(u64, u64)>::from_val(env, &res), (8, 4));

    let res = runtime.invoke_contract(addr, "dup_from_call", vec![]);
    let expected: Val = 7_u64.into_val(env);
    assert!(expected.shallow_eq(&res));
}
