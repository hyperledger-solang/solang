// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::testutils::Events;
use soroban_sdk::{Bytes, FromVal, IntoVal, Map, String, Symbol, TryFromVal, Val};

// `string(b)` and `bytes(s)` dropped their target type in codegen, because `string` and
// `bytes` share a memory representation. On Soroban they are different host objects, so a
// converted value was stored, pushed or emitted as the wrong object type.

// from sorobench: array/string_bytes_conversion.sol
#[test]
fn string_from_bytes_in_storage() {
    let runtime = build_solidity(
        r#"contract Test {
    string s;
    bytes b;

    function f(string memory _s, uint64 n) public returns (bytes1) {
        b = bytes(_s);
        s = string(b);
        return bytes(s)[n];
    }

    function l() public view returns (uint64) {
        return uint64(bytes(s).length);
    }

    function get() public view returns (string memory) {
        return s;
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    runtime.invoke_contract(
        addr,
        "f",
        vec![
            String::from_str(env, "abcdef").into_val(env),
            2_u64.into_val(env),
        ],
    );

    let res = runtime.invoke_contract(addr, "l", vec![]);
    assert_eq!(u64::from_val(env, &res), 6);

    let res = runtime.invoke_contract(addr, "get", vec![]);
    assert_eq!(String::from_val(env, &res), String::from_str(env, "abcdef"));
}

#[test]
fn conversions_keep_their_type() {
    let runtime = build_solidity(
        r#"contract Test {
    struct S {
        string name;
    }

    string s;
    bytes b;
    S rec;
    mapping(uint64 => string) names;
    string[] list;

    function to_string() public returns (string memory) {
        bytes memory m = "abc";
        s = string(m);
        return s;
    }

    function to_bytes() public returns (bytes memory) {
        string memory m = "xyz";
        b = bytes(m);
        return b;
    }

    function in_struct_mapping_and_array() public returns (uint64) {
        bytes memory m = "hi";
        rec.name = string(m);
        names[1] = string(m);
        list.push(string(m));
        return uint64(bytes(rec.name).length) * 100
            + uint64(bytes(names[1]).length) * 10
            + uint64(bytes(list[0]).length);
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "to_string", vec![]);
    assert_eq!(String::from_val(env, &res), String::from_str(env, "abc"));

    let res = runtime.invoke_contract(addr, "to_bytes", vec![]);
    assert_eq!(Bytes::from_val(env, &res), Bytes::from_slice(env, b"xyz"));

    let res = runtime.invoke_contract(addr, "in_struct_mapping_and_array", vec![]);
    assert_eq!(u64::from_val(env, &res), 222);
}

#[test]
fn converted_string_emitted_as_string() {
    let runtime = build_solidity(
        r#"contract Test {
    event Named(string name);

    function f() public {
        bytes memory m = "abc";
        emit Named(string(m));
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    runtime.invoke_contract(addr, "f", vec![]);

    let events = env.events().all();
    let (_, _, data) = events.last().unwrap();
    let data: Val = data;

    // the event data is a map keyed by field name; the "name" field is a String, not Bytes
    let map = Map::<Symbol, Val>::from_val(env, &data);
    let field = map.get(Symbol::new(env, "name")).unwrap();
    let name = String::try_from_val(env, &field).unwrap();
    assert_eq!(name, String::from_str(env, "abc"));
}
