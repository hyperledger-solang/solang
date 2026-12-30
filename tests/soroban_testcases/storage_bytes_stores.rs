// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{Bytes, FromVal};

/// `data[i] = value` changes one byte, so the stores before it are still needed
#[test]
fn stores_before_changing_a_byte() {
    let runtime = build_solidity(
        r#"contract Data {
            bytes data = "hello";

            function two_bytes() public returns (bytes memory) {
                data[0] = 0x41;
                data[1] = 0x42;
                return data;
            }

            function assign_first() public returns (bytes memory) {
                data = "world";
                data[1] = 0x43;
                return data;
            }

            function loop() public returns (bytes memory) {
                for (uint32 i = 0; i < 4; i++) {
                    data[i] = 0x44;
                    if (i == 2) {
                        data[0] = 0x45;
                    }
                }
                return data;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "two_bytes", vec![]);
    assert_eq!(Bytes::from_val(env, &res), Bytes::from_slice(env, b"ABllo"));

    let res = runtime.invoke_contract(addr, "assign_first", vec![]);
    assert_eq!(Bytes::from_val(env, &res), Bytes::from_slice(env, b"wCrld"));

    let res = runtime.invoke_contract(addr, "loop", vec![]);
    assert_eq!(Bytes::from_val(env, &res), Bytes::from_slice(env, b"EDDDd"));
}

/// `data[i]` reads the bytes, so the stores before it are needed
#[test]
fn stores_before_reading_a_byte() {
    let runtime = build_solidity(
        r#"contract Data {
            bytes data = "hello";
            uint32 found;

            function read() public returns (bytes memory) {
                data[1] = 0x41;
                bytes1 first = data[1];
                data = "world";
                bytes1 second = data[1];
                data = "";
                return bytes.concat(first, second);
            }

            function condition() public returns (uint32) {
                data = "abc";
                if (data[2] == 0x63) {
                    found = 7;
                }
                data = "def";
                return found;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "read", vec![]);
    assert_eq!(Bytes::from_val(env, &res), Bytes::from_slice(env, b"Ao"));

    let res = runtime.invoke_contract(addr, "condition", vec![]);
    assert_eq!(u32::from_val(env, &res), 7);
}
