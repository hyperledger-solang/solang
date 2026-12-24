// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{Bytes, FromVal, IntoVal, String};

const STORE: &str = r#"
    contract Store {
        bytes32 public persistent stored32;
        bytes4 public persistent stored4;
        string public persistent stored_string;
        bytes public persistent stored_bytes;

        function set(bytes32 v) public {
            stored32 = v;
        }

        function set4(bytes4 v) public {
            stored4 = v;
        }

        function set_string(string memory v) public {
            stored_string = v;
        }

        function set_bytes(bytes memory v) public {
            stored_bytes = v;
        }
    }
"#;

const CALLER: &str = r#"
    interface Store {
        function set(bytes32 v) external;
        function set4(bytes4 v) external;
        function set_string(string memory v) external;
        function set_bytes(bytes memory v) external;
    }

    contract C {
        function g(Store s) public {
            s.set("abc");
        }

        function g4(Store s) public {
            s.set4("ab");
        }

        function g_string(Store s) public {
            s.set_string("hello");
        }

        function g_bytes(Store s) public {
            s.set_bytes(hex"deadbeef");
        }
    }
"#;

#[test]
fn bytes32_literal_external_call() {
    let mut runtime = build_solidity(STORE, |_| {});
    let store = runtime.contracts.last().unwrap().clone();
    let caller = runtime.deploy_contract(CALLER);
    let env = &runtime.env;

    // The exact sample from issue #2064: a string literal passed straight
    // into an external call taking bytes32 used to crash the compiler.
    runtime.invoke_contract(&caller, "g", vec![store.clone().into_val(env)]);

    let stored = Bytes::from_val(env, &runtime.invoke_contract(&store, "stored32", vec![]));
    let mut expected = b"abc".to_vec();
    expected.resize(32, 0);
    assert_eq!(stored, Bytes::from_slice(env, &expected));
}

#[test]
fn literal_external_call_variants() {
    let mut runtime = build_solidity(STORE, |_| {});
    let store = runtime.contracts.last().unwrap().clone();
    let caller = runtime.deploy_contract(CALLER);
    let env = &runtime.env;

    runtime.invoke_contract(&caller, "g4", vec![store.clone().into_val(env)]);
    let stored4 = Bytes::from_val(env, &runtime.invoke_contract(&store, "stored4", vec![]));
    assert_eq!(stored4, Bytes::from_slice(env, b"ab\0\0"));

    // String and bytes literals must be encoded as String/Bytes objects,
    // not as Symbols like the callee name.
    runtime.invoke_contract(&caller, "g_string", vec![store.clone().into_val(env)]);
    let stored_string = String::from_val(
        env,
        &runtime.invoke_contract(&store, "stored_string", vec![]),
    );
    assert_eq!(stored_string, String::from_str(env, "hello"));

    runtime.invoke_contract(&caller, "g_bytes", vec![store.clone().into_val(env)]);
    let stored_bytes = Bytes::from_val(
        env,
        &runtime.invoke_contract(&store, "stored_bytes", vec![]),
    );
    assert_eq!(
        stored_bytes,
        Bytes::from_slice(env, &[0xde, 0xad, 0xbe, 0xef])
    );
}
