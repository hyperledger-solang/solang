// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, U256};

const CONTRACT: &str = r#"
contract C {
    enum E { A, B, C }
    enum Single { Only }
    E stored;

    function from_u8(uint32 x) public pure returns (uint32) { return uint32(E(uint8(x))); }
    function from_u32(uint32 x) public pure returns (uint32) { return uint32(E(x)); }
    function from_u64(uint64 x) public pure returns (uint32) { return uint32(E(x)); }
    function from_u256(uint256 x) public pure returns (uint32) { return uint32(E(x)); }
    function from_i32(int32 x) public pure returns (uint32) { return uint32(E(x)); }
    function single(uint32 x) public pure returns (uint32) { return uint32(Single(x)); }

    function store(uint32 x) public returns (uint32) {
        stored = E(x);
        return uint32(stored);
    }
}"#;

#[test]
fn integer_in_range_converts_to_enum() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for x in 0..3u32 {
        for (function, arg) in [
            ("from_u8", x.into_val(env)),
            ("from_u32", x.into_val(env)),
            ("from_u64", u64::from(x).into_val(env)),
            ("from_u256", U256::from_u32(env, x).into_val(env)),
            ("from_i32", (x as i32).into_val(env)),
            ("store", x.into_val(env)),
        ] {
            let res = runtime.invoke_contract(addr, function, vec![arg]);
            assert_eq!(u32::from_val(env, &res), x, "{function}({x})");
        }
    }

    let res = runtime.invoke_contract(addr, "single", vec![0_u32.into_val(env)]);
    assert_eq!(u32::from_val(env, &res), 0);
}

#[test]
fn integer_out_of_range_reverts() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let above_u64 = U256::from_u128(env, 1 << 64);

    for (function, arg) in [
        ("from_u8", 3_u32.into_val(env)),
        ("from_u8", 255_u32.into_val(env)),
        ("from_u32", 3_u32.into_val(env)),
        // these would be a member if the value was truncated first
        ("from_u32", 256_u32.into_val(env)),
        ("from_u64", (1_u64 << 32).into_val(env)),
        ("from_u256", above_u64.into_val(env)),
        ("from_i32", (-1_i32).into_val(env)),
        ("from_i32", (-256_i32).into_val(env)),
        ("single", 1_u32.into_val(env)),
        ("store", 3_u32.into_val(env)),
    ] {
        let logs = runtime.invoke_contract_expect_error(addr, function, vec![arg]);
        assert!(
            logs.iter()
                .any(|log| log.contains("value is not a member of the enum")),
            "{function}: {logs:?}"
        );
    }
}
