// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

// `.length` of an array stored behind a mapping read the array with `vec_get` on the map
// handle, which traps. https://github.com/hyperledger-solang/solang/issues/2127

#[test]
fn length_of_array_in_mapping() {
    let runtime = build_solidity(
        r#"contract C {
    struct S {
        uint32 n;
        uint64[] items;
    }

    mapping(uint64 => uint64[]) lists;
    mapping(uint64 => S) records;
    mapping(uint64 => mapping(uint64 => uint64[])) nested;

    function set(uint64 k, uint64 len) public {
        lists[k] = new uint64[](len);
        records[k].items = new uint64[](len + 1);
        nested[k][k] = new uint64[](len + 2);
    }

    function list_len(uint64 k) public view returns (uint64) {
        return uint64(lists[k].length);
    }

    function record_len(uint64 k) public view returns (uint64) {
        return uint64(records[k].items.length);
    }

    function nested_len(uint64 k) public view returns (uint64) {
        return uint64(nested[k][k].length);
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    // missing keys read as empty arrays
    for f in ["list_len", "record_len", "nested_len"] {
        let res = runtime.invoke_contract(addr, f, vec![1_u64.into_val(env)]);
        assert_eq!(u64::from_val(env, &res), 0, "{f}");
    }

    runtime.invoke_contract(addr, "set", vec![1_u64.into_val(env), 3_u64.into_val(env)]);

    let res = runtime.invoke_contract(addr, "list_len", vec![1_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 3);

    let res = runtime.invoke_contract(addr, "record_len", vec![1_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 4);

    let res = runtime.invoke_contract(addr, "nested_len", vec![1_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 5);

    // other keys are untouched
    let res = runtime.invoke_contract(addr, "list_len", vec![2_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 0);
}
