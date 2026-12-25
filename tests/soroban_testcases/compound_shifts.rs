// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

#[test]
fn amount_in_storage() {
    let runtime = build_solidity(
        r#"contract C {
            uint64 stored = 5;
            uint64 bits = 3;
            uint32 small_bits = 3;

            function l(uint64 v) public view returns (uint64) { v <<= bits; return v; }
            function r(uint64 v) public view returns (uint64) { v >>= bits; return v; }
            function l_small(uint64 v) public view returns (uint64) { v <<= small_bits; return v; }
            function both() public returns (uint64) { stored <<= bits; return stored; }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    for (f, expected) in [("l", 800_u64), ("r", 12), ("l_small", 800)] {
        let res = runtime.invoke_contract(addr, f, vec![100_u64.into_val(env)]);
        assert_eq!(u64::from_val(env, &res), expected, "{f}(100)");
    }
    let res = runtime.invoke_contract(addr, "both", vec![]);
    assert_eq!(u64::from_val(env, &res), 40);
}

// Separate from the storage variables: without the load the compiler panics here, so nothing else
// in the same contract could be checked.
#[test]
fn amount_in_mapping() {
    let runtime = build_solidity(
        r#"contract C {
            mapping(uint32 => uint64) amounts;

            function in_mapping(uint64 v) public returns (uint64) {
                amounts[7] = 3;
                v <<= amounts[7];
                return v;
            }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "in_mapping", vec![100_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 800);
}

#[test]
fn amount_in_memory() {
    let runtime = build_solidity(
        r#"contract C {
            struct S { uint32 bits; }

            function in_array(uint32 v) public pure returns (uint32) {
                uint32[] memory a = new uint32[](2);
                a[1] = 3;
                v <<= a[1];
                return v;
            }
            function in_struct(uint32 v) public pure returns (uint32) {
                S memory s = S(3);
                v >>= s.bits;
                return v;
            }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "in_array", vec![100_u32.into_val(env)]);
    assert_eq!(u32::from_val(env, &res), 800);
    let res = runtime.invoke_contract(addr, "in_struct", vec![100_u32.into_val(env)]);
    assert_eq!(u32::from_val(env, &res), 12);
}
