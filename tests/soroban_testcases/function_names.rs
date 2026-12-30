// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, String, U256};

// The runtime library is linked into the contract. A public function with the name of a runtime
// function must not clash with it, and must not be called in place of it.
#[test]
fn public_function_with_name_of_runtime_function() {
    let runtime = build_solidity(
        r#"
contract C {
    uint64 value = 3;

    function bits(uint64 a) public pure returns (uint64) { return a + 1; }
    function shl128(uint64 a) public pure returns (uint64) { return a + 2; }
    function vector_new(uint64 a) public pure returns (uint64) { return bits(a) + 3; }
    function soroban_malloc(uint64 a) public pure returns (uint64) { return a + 4; }
    function udivmod256(uint64 a) public pure returns (uint64) { return a + 5; }
    function memcpy(uint64 a) public pure returns (uint64) { return a + 7; }
    function memset(uint64 a) public pure returns (uint64) { return a + 8; }
    function storage_initializer(uint64 a) public view returns (uint64) { return a + value; }

    // these need the runtime functions
    function divide(uint256 a, uint256 b) public pure returns (uint256) { return a / b; }
    function join(string memory a, string memory b) public pure returns (string memory) {
        return string.concat(a, b);
    }
    function array(uint32 n) public pure returns (uint64) {
        uint64[] memory v = new uint64[](n);
        v[n - 1] = 9;
        return v[0] + v[n - 1];
    }
}"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for (function, expected) in [
        ("bits", 11),
        ("shl128", 12),
        ("vector_new", 14),
        ("soroban_malloc", 14),
        ("udivmod256", 15),
        ("memcpy", 17),
        ("memset", 18),
        ("storage_initializer", 13),
    ] {
        let res = runtime.invoke_contract(addr, function, vec![10_u64.into_val(env)]);
        assert_eq!(u64::from_val(env, &res), expected, "{function}");
    }

    let a = U256::from_u128(env, u128::MAX);
    let b = U256::from_u128(env, u128::MAX / 5);
    let res = runtime.invoke_contract(addr, "divide", vec![a.into_val(env), b.into_val(env)]);
    assert_eq!(U256::from_val(env, &res), U256::from_u32(env, 5));

    let args = vec![
        String::from_str(env, "abc").into_val(env),
        String::from_str(env, "de").into_val(env),
    ];
    let res = runtime.invoke_contract(addr, "join", args);
    assert_eq!(String::from_val(env, &res), String::from_str(env, "abcde"));

    let res = runtime.invoke_contract(addr, "array", vec![4_u32.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 9);
}
