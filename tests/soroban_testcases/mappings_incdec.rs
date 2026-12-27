// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{testutils::Address as _, Address, FromVal, IntoVal};

// `++` / `--` on a storage path through a mapping read the old value with `vec_get` on the
// map handle, which traps. https://github.com/hyperledger-solang/solang/issues/2125

#[test]
fn increment_mapping_element() {
    let runtime = build_solidity(
        r#"contract C {
    mapping(uint64 => uint64) m;

    function post(uint64 k) public returns (uint64) {
        uint64 old = m[k]++;
        return old;
    }

    function pre(uint64 k) public returns (uint64) {
        return ++m[k];
    }

    function dec(uint64 k) public returns (uint64) {
        m[k]--;
        return m[k];
    }

    function get(uint64 k) public view returns (uint64) {
        return m[k];
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    // a missing key starts at 0
    let res = runtime.invoke_contract(addr, "post", vec![1_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 0);

    let res = runtime.invoke_contract(addr, "pre", vec![1_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 2);

    let res = runtime.invoke_contract(addr, "dec", vec![1_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 1);

    // other keys are untouched
    let res = runtime.invoke_contract(addr, "get", vec![2_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 0);

    // decrementing a missing key underflows and reverts
    let logs = runtime.invoke_contract_expect_error(addr, "dec", vec![3_u64.into_val(env)]);
    assert!(!logs.is_empty());
}

#[test]
fn increment_struct_field_in_mapping() {
    let runtime = build_solidity(
        r#"contract C {
    struct Votes {
        uint32 yes;
        uint64 no;
    }

    mapping(uint64 => Votes) votes;
    mapping(address => mapping(uint64 => uint64)) nested;

    function vote(uint64 id, bool yes) public returns (uint64) {
        if (yes) {
            votes[id].yes++;
        } else {
            ++votes[id].no;
        }
        return uint64(votes[id].yes) * 100 + votes[id].no;
    }

    function bump(address a) public returns (uint64) {
        nested[a][7]++;
        nested[a][7]++;
        return nested[a][7];
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "vote", vec![1_u64.into_val(env), true.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 100);

    let res = runtime.invoke_contract(addr, "vote", vec![1_u64.into_val(env), false.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 101);

    let res = runtime.invoke_contract(addr, "vote", vec![1_u64.into_val(env), true.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 201);

    let a = Address::generate(env);
    let res = runtime.invoke_contract(addr, "bump", vec![a.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 2);
}
