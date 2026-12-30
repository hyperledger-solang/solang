// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{BytesN, FromVal};

/// `uint16(300)` has a type, so `uint8(uint16(300))` truncates it like any other uint16 value. The
/// expected values are the results on Ethereum.
#[test]
fn integer_constants() {
    let runtime = build_solidity(
        r#"contract C {
            uint8 constant LOW = uint8(uint256(0x1234));
            int8 sign = int8(uint8(0x80));

            function unsigned() public returns (uint32, uint32, uint32, uint32) {
                uint8 fits = uint8(uint16(200));
                uint32 full = uint32(uint64(0xffffffff));

                return (fits, uint8(uint16(300)), full, LOW);
            }

            function signed() public returns (int32, int32, int32, int32) {
                int32 negative = int32(uint32(0xfffffffe));

                return (int8(uint8(200)), int8(int16(-300)), negative, sign);
            }

            function wide() public returns (bool, bool, bool) {
                int256 lowest = int256(
                    uint256(0x8000000000000000000000000000000000000000000000000000000000000000)
                );
                uint128 low = uint128(uint256(0x1234567890abcdef1234567890abcdef1234567890abcdef));
                uint256 full = uint256(bytes32(uint256(int256(-1))));

                return (
                    lowest == type(int256).min,
                    low == 0x1234567890abcdef1234567890abcdef,
                    full == type(uint256).max
                );
            }

            function from_bytes() public returns (uint32, int32) {
                return (uint32(bytes4(0x87654321)), int32(uint32(bytes4(0xffffffff))));
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "unsigned", vec![]);
    assert_eq!(
        <(u32, u32, u32, u32)>::from_val(env, &res),
        (200, 44, u32::MAX, 0x34)
    );

    let res = runtime.invoke_contract(addr, "signed", vec![]);
    assert_eq!(
        <(i32, i32, i32, i32)>::from_val(env, &res),
        (-56, -44, -2, -128)
    );

    let res = runtime.invoke_contract(addr, "wide", vec![]);
    assert_eq!(
        <(bool, bool, bool)>::from_val(env, &res),
        (true, true, true)
    );

    let res = runtime.invoke_contract(addr, "from_bytes", vec![]);
    assert_eq!(<(u32, i32)>::from_val(env, &res), (0x87654321, -1));
}

/// Constants of type bytesN are padded with zeros on the right, or cut on the right
#[test]
fn bytes_constants() {
    let runtime = build_solidity(
        r#"contract C {
            bytes8 stored = bytes4(0x12345678);
            mapping(bytes4 => uint32) values;

            function longer(bytes8 value) internal returns (bytes8) {
                return value;
            }

            function variable() public returns (bytes8) {
                bytes8 value = bytes4(0x12345678);
                return value;
            }

            function state_variable() public returns (bytes8) {
                return stored;
            }

            function argument() public returns (bytes8) {
                return longer(bytes4(uint32(0x12345678)));
            }

            function shorter() public returns (bytes2) {
                bytes2 value = bytes2(bytes8(0x1122334455667788));
                return value;
            }

            function operators() public returns (bytes2, bool, uint32) {
                bytes2 both = bytes1(0xff) | bytes2(0x1234);

                values[bytes4(0x12000000)] = 5;

                return (both, bytes4(0x12000000) == bytes1(0x12), values[bytes1(0x12)]);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let padded = BytesN::from_array(env, &[0x12, 0x34, 0x56, 0x78, 0, 0, 0, 0]);

    for function in ["variable", "state_variable", "argument"] {
        let res = runtime.invoke_contract(addr, function, vec![]);
        assert_eq!(BytesN::<8>::from_val(env, &res), padded);
    }

    let res = runtime.invoke_contract(addr, "shorter", vec![]);
    assert_eq!(
        BytesN::<2>::from_val(env, &res),
        BytesN::from_array(env, &[0x11, 0x22])
    );

    let res = runtime.invoke_contract(addr, "operators", vec![]);
    assert_eq!(
        <(BytesN<2>, bool, u32)>::from_val(env, &res),
        (BytesN::from_array(env, &[0xff, 0x34]), true, 5)
    );
}
