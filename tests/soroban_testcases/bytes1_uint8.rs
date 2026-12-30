// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{Bytes, FromVal, IntoVal};

#[test]
fn converted_value_as_mapping_key() {
    let runtime = build_solidity(
        r#"contract C {
            mapping(uint8 => uint32) by_number;
            mapping(bytes1 => uint32) by_byte;

            function set_number(uint8 k, uint32 v) public { by_number[k] = v; }
            function get_number(bytes1 b) public view returns (uint32) { return by_number[uint8(b)]; }
            function set_byte(bytes1 k, uint32 v) public { by_byte[k] = v; }
            function get_byte(uint8 n) public view returns (uint32) { return by_byte[bytes1(n)]; }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    let byte = || Bytes::from_slice(env, b"A").into_val(env);
    let number = || 65_u32.into_val(env);

    runtime.invoke_contract(addr, "set_number", vec![number(), 7_u32.into_val(env)]);
    let res = runtime.invoke_contract(addr, "get_number", vec![byte()]);
    assert_eq!(u32::from_val(env, &res), 7, "get_number(\"A\")");

    runtime.invoke_contract(addr, "set_byte", vec![byte(), 9_u32.into_val(env)]);
    let res = runtime.invoke_contract(addr, "get_byte", vec![number()]);
    assert_eq!(u32::from_val(env, &res), 9);
}

#[test]
fn converted_value_in_expression() {
    let runtime = build_solidity(
        r#"contract C {
            function widen(bytes1 b) public pure returns (uint256) { return uint256(uint8(b)); }
            function digit(bytes4 b) public pure returns (uint32) { return uint8(b[1]) - 48; }
            function back(uint8 n) public pure returns (bytes4) { return bytes4(bytes1(n)); }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let byte = Bytes::from_slice(env, &[200]);
    let res = runtime.invoke_contract(addr, "widen", vec![byte.into_val(env)]);
    assert_eq!(
        soroban_sdk::U256::from_val(env, &res),
        soroban_sdk::U256::from_u32(env, 200)
    );
    let bytes = Bytes::from_slice(env, b"1735");
    let res = runtime.invoke_contract(addr, "digit", vec![bytes.into_val(env)]);
    assert_eq!(u32::from_val(env, &res), 7);
    let res = runtime.invoke_contract(addr, "back", vec![65_u32.into_val(env)]);
    assert_eq!(
        Bytes::from_val(env, &res),
        Bytes::from_slice(env, b"A\0\0\0")
    );
}
