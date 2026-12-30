// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{testutils::Address as _, Address, FromVal, IntoVal, Val};

// `push()` without an argument on an array whose elements are mappings (or structs that
// contain a mapping) panicked in codegen, because a mapping has no plain default value, and on
// an array of addresses LLVM aborted, because there is no zero address on Soroban. The new
// element is now the Soroban default: an empty map, or a void address.

#[test]
fn push_mapping_elements() {
    let runtime = build_solidity(
        r#"contract C {
            mapping(uint64 => uint64)[] a;

            function grow() public returns (uint64) {
                a.push();
                return uint64(a.length);
            }
            function set(uint64 i, uint64 k, uint64 v) public {
                a[i][k] = v;
            }
            function get(uint64 i, uint64 k) public view returns (uint64) {
                return a[i][k];
            }
            function shrink() public {
                a.pop();
            }
            function len() public view returns (uint64) {
                return uint64(a.length);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    let v = |x: u64| -> Val { x.into_val(env) };

    let res = runtime.invoke_contract(addr, "grow", vec![]);
    assert_eq!(u64::from_val(env, &res), 1);
    let res = runtime.invoke_contract(addr, "grow", vec![]);
    assert_eq!(u64::from_val(env, &res), 2);

    // a new element is an empty mapping
    let res = runtime.invoke_contract(addr, "get", vec![v(1), v(7)]);
    assert_eq!(u64::from_val(env, &res), 0);

    runtime.invoke_contract(addr, "set", vec![v(0), v(7), v(70)]);
    runtime.invoke_contract(addr, "set", vec![v(1), v(7), v(71)]);
    runtime.invoke_contract(addr, "set", vec![v(1), v(8), v(81)]);

    // the elements are separate mappings
    let res = runtime.invoke_contract(addr, "get", vec![v(0), v(7)]);
    assert_eq!(u64::from_val(env, &res), 70);
    let res = runtime.invoke_contract(addr, "get", vec![v(1), v(7)]);
    assert_eq!(u64::from_val(env, &res), 71);
    let res = runtime.invoke_contract(addr, "get", vec![v(0), v(8)]);
    assert_eq!(u64::from_val(env, &res), 0);
    let res = runtime.invoke_contract(addr, "get", vec![v(1), v(8)]);
    assert_eq!(u64::from_val(env, &res), 81);

    runtime.invoke_contract(addr, "shrink", vec![]);
    let res = runtime.invoke_contract(addr, "len", vec![]);
    assert_eq!(u64::from_val(env, &res), 1);
    let res = runtime.invoke_contract(addr, "get", vec![v(0), v(7)]);
    assert_eq!(u64::from_val(env, &res), 70);
}

#[test]
fn push_struct_with_mapping() {
    let runtime = build_solidity(
        r#"contract C {
            struct Account {
                uint64 id;
                mapping(uint64 => uint64) balance;
            }
            Account[] accounts;

            function open(uint64 id) public returns (uint64) {
                accounts.push();
                uint64 n = uint64(accounts.length);
                accounts[n - 1].id = id;
                return n;
            }
            function credit(uint64 i, uint64 token, uint64 amount) public {
                accounts[i].balance[token] += amount;
            }
            function id(uint64 i) public view returns (uint64) {
                return accounts[i].id;
            }
            function balance(uint64 i, uint64 token) public view returns (uint64) {
                return accounts[i].balance[token];
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    let v = |x: u64| -> Val { x.into_val(env) };

    let res = runtime.invoke_contract(addr, "open", vec![v(10)]);
    assert_eq!(u64::from_val(env, &res), 1);
    let res = runtime.invoke_contract(addr, "open", vec![v(20)]);
    assert_eq!(u64::from_val(env, &res), 2);

    runtime.invoke_contract(addr, "credit", vec![v(0), v(1), v(5)]);
    runtime.invoke_contract(addr, "credit", vec![v(0), v(1), v(4)]);
    runtime.invoke_contract(addr, "credit", vec![v(1), v(1), v(3)]);

    let res = runtime.invoke_contract(addr, "id", vec![v(1)]);
    assert_eq!(u64::from_val(env, &res), 20);
    let res = runtime.invoke_contract(addr, "balance", vec![v(0), v(1)]);
    assert_eq!(u64::from_val(env, &res), 9);
    let res = runtime.invoke_contract(addr, "balance", vec![v(1), v(1)]);
    assert_eq!(u64::from_val(env, &res), 3);
    let res = runtime.invoke_contract(addr, "balance", vec![v(1), v(2)]);
    assert_eq!(u64::from_val(env, &res), 0);
}

#[test]
fn push_address_elements() {
    let runtime = build_solidity(
        r#"contract C {
            address[] owners;

            function grow() public returns (uint64) {
                owners.push();
                return uint64(owners.length);
            }
            function set(uint64 i, address a) public {
                owners[i] = a;
            }
            function get(uint64 i) public view returns (address) {
                return owners[i];
            }
            function shrink() public returns (uint64) {
                owners.pop();
                return uint64(owners.length);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    let v = |x: u64| -> Val { x.into_val(env) };

    let alice = Address::generate(env);
    let bob = Address::generate(env);

    let res = runtime.invoke_contract(addr, "grow", vec![]);
    assert_eq!(u64::from_val(env, &res), 1);
    let res = runtime.invoke_contract(addr, "grow", vec![]);
    assert_eq!(u64::from_val(env, &res), 2);

    runtime.invoke_contract(addr, "set", vec![v(0), alice.into_val(env)]);
    runtime.invoke_contract(addr, "set", vec![v(1), bob.into_val(env)]);

    let res = runtime.invoke_contract(addr, "get", vec![v(0)]);
    assert_eq!(Address::from_val(env, &res), alice);
    let res = runtime.invoke_contract(addr, "get", vec![v(1)]);
    assert_eq!(Address::from_val(env, &res), bob);

    let res = runtime.invoke_contract(addr, "shrink", vec![]);
    assert_eq!(u64::from_val(env, &res), 1);
    let res = runtime.invoke_contract(addr, "get", vec![v(0)]);
    assert_eq!(Address::from_val(env, &res), alice);
}
