// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{Bytes, FromVal, String};

#[test]
fn inline_array_and_struct_literals_keep_string_and_bytes_as_vectors() {
    let src = r#"
        contract C {
            string persistent s = "doh";

            struct Pair {
                string a;
                bytes b;
            }

            function inline_strings() public view returns (string memory, string memory, string memory) {
                string memory t = "ray";
                string[3] memory x = [s, t, "mi"];
                return (x[0], x[1], x[2]);
            }

            function struct_with_local_strings() public pure returns (string memory, bytes memory) {
                string memory label = "hello";
                bytes memory payload = hex"deadbeef";
                Pair memory p = Pair(label, payload);
                return (p.a, p.b);
            }

            function cast_return() public pure returns (bytes memory) {
                string memory label = "cast";
                return bytes(label);
            }
        }
    "#;

    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "inline_strings", vec![]);
    let (s0, s1, s2) = <(String, String, String)>::from_val(env, &res);
    assert_eq!(s0, String::from_str(env, "doh"));
    assert_eq!(s1, String::from_str(env, "ray"));
    assert_eq!(s2, String::from_str(env, "mi"));

    let res = runtime.invoke_contract(addr, "struct_with_local_strings", vec![]);
    let (a, b) = <(String, Bytes)>::from_val(env, &res);
    assert_eq!(a, String::from_str(env, "hello"));
    assert_eq!(b, Bytes::from_slice(env, &[0xde, 0xad, 0xbe, 0xef]));

    let res = runtime.invoke_contract(addr, "cast_return", vec![]);
    assert_eq!(Bytes::from_val(env, &res), Bytes::from_slice(env, b"cast"));
}
