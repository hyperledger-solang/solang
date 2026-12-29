// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{BytesN, FromVal, Val};

/// An element of a `bytes` in storage is converted like any other bytes1
#[test]
fn convert_element() {
    let runtime = build_solidity(
        r#"contract C {
            bytes data = hex"0183ff7f";

            struct Pair {
                bytes4 first;
                int8 second;
            }

            function wide(bytes4 x) internal pure returns (bytes4) {
                return x >> 8;
            }

            function explicit_conversion() public view returns (bytes4) {
                return bytes4(data[1]);
            }

            function implicit_conversion() public view returns (bytes4) {
                bytes4 x = data[1];

                return x;
            }

            function argument() public view returns (bytes4) {
                return wide(data[1]);
            }

            function member() public view returns (bytes4) {
                Pair memory pair = Pair(data[2], int8(uint8(data[1])));

                assert(pair.second == -125);

                return pair.first;
            }

            function destructure() public view returns (bytes4) {
                (bytes4 x, bytes1 y) = (data[3], data[0]);

                assert(y == 0x01);

                return x;
            }

            function negative() public view returns (uint64 count) {
                for (uint32 i = 0; i < data.length; i++) {
                    if (int8(uint8(data[i])) < 0) {
                        count++;
                    }
                }
            }

            function compare() public view returns (bool) {
                return data[1] == bytes4(hex"83000000")
                    && data[1] < bytes2(hex"8301")
                    && bytes32(data[2]) == bytes32(hex"ff")
                    && data[0] != data[1];
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let bytes4 = |function: &str| -> [u8; 4] {
        let res = runtime.invoke_contract(addr, function, vec![]);

        BytesN::<4>::from_val(env, &res).to_array()
    };

    assert_eq!(bytes4("explicit_conversion"), [0x83, 0, 0, 0]);
    assert_eq!(bytes4("implicit_conversion"), [0x83, 0, 0, 0]);
    assert_eq!(bytes4("argument"), [0, 0x83, 0, 0]);
    assert_eq!(bytes4("member"), [0xff, 0, 0, 0]);
    assert_eq!(bytes4("destructure"), [0x7f, 0, 0, 0]);

    let res = runtime.invoke_contract(addr, "negative", vec![]);
    assert_eq!(u64::from_val(env, &res), 2);

    let res = runtime.invoke_contract(addr, "compare", vec![]);
    assert!(Val::from_bool(true).as_val().shallow_eq(&res));
}
