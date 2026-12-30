// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, String};

// `type(C).name` was lowered to a raw bytes constant instead of a string in memory, so
// returning it made LLVM abort on Soroban. It is now built like a string literal.

#[test]
fn type_name_is_returned_as_a_string() {
    let runtime = build_solidity(
        r#"interface IToken {
            function transfer(address to, int128 amount) external;
        }

        contract Registry {
            function own() public pure returns (string memory) {
                return type(Registry).name;
            }
            function iface() public pure returns (string memory) {
                return type(IToken).name;
            }
            function local() public pure returns (string memory) {
                string memory s = type(Registry).name;
                return s;
            }
            function len() public pure returns (uint32) {
                return uint32(bytes(type(IToken).name).length);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "own", vec![]);
    assert_eq!(
        String::from_val(env, &res),
        String::from_str(env, "Registry")
    );

    let res = runtime.invoke_contract(addr, "iface", vec![]);
    assert_eq!(String::from_val(env, &res), String::from_str(env, "IToken"));

    let res = runtime.invoke_contract(addr, "local", vec![]);
    assert_eq!(
        String::from_val(env, &res),
        String::from_str(env, "Registry")
    );

    let res = runtime.invoke_contract(addr, "len", vec![]);
    assert_eq!(u32::from_val(env, &res), 6);
}
