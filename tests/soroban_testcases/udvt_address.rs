// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{testutils::Address as _, Address, FromVal, IntoVal};

// A user-defined value type that wraps `address` crashed the compiler on every use
// (`T.wrap`, `T.unwrap`, storage, mapping keys), because the emitter had no cast between
// a user type and the type it wraps. https://github.com/hyperledger-solang/solang/issues/1722

#[test]
fn address_user_type_round_trip() {
    let runtime = build_solidity(
        r#"type Owner is address;
        contract C {
            Owner saved;
            mapping(Owner => uint64) balances;

            function wrap(address a) public pure returns (Owner) {
                return Owner.wrap(a);
            }
            function unwrap(Owner o) public pure returns (address) {
                return Owner.unwrap(o);
            }
            function save(address a) public {
                saved = Owner.wrap(a);
            }
            function load() public view returns (address) {
                return Owner.unwrap(saved);
            }
            function credit(address a, uint64 v) public {
                balances[Owner.wrap(a)] += v;
            }
            function balance(Owner o) public view returns (uint64) {
                return balances[o];
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let alice = Address::generate(env);
    let bob = Address::generate(env);

    let res = runtime.invoke_contract(addr, "wrap", vec![alice.into_val(env)]);
    assert_eq!(Address::from_val(env, &res), alice);

    let res = runtime.invoke_contract(addr, "unwrap", vec![bob.into_val(env)]);
    assert_eq!(Address::from_val(env, &res), bob);

    runtime.invoke_contract(addr, "save", vec![alice.into_val(env)]);
    let res = runtime.invoke_contract(addr, "load", vec![]);
    assert_eq!(Address::from_val(env, &res), alice);

    runtime.invoke_contract(
        addr,
        "credit",
        vec![alice.into_val(env), 5_u64.into_val(env)],
    );
    runtime.invoke_contract(
        addr,
        "credit",
        vec![alice.into_val(env), 2_u64.into_val(env)],
    );
    runtime.invoke_contract(addr, "credit", vec![bob.into_val(env), 9_u64.into_val(env)]);

    let res = runtime.invoke_contract(addr, "balance", vec![alice.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 7);
    let res = runtime.invoke_contract(addr, "balance", vec![bob.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 9);
}

// the example from the issue
#[test]
fn address_user_type_in_nested_mapping() {
    let runtime = build_solidity(
        r#"contract C {
            type T is address;
            struct S {
                mapping(uint64 => T) a;
                uint64 n;
            }
            mapping(T => S) m;

            function set(address a) external {
                m[T.wrap(a)].a[0] = T.wrap(a);
            }
            function get(address a) external view returns (address) {
                return T.unwrap(m[T.wrap(a)].a[0]);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    let alice = Address::generate(env);

    runtime.invoke_contract(addr, "set", vec![alice.into_val(env)]);
    let res = runtime.invoke_contract(addr, "get", vec![alice.into_val(env)]);
    assert_eq!(Address::from_val(env, &res), alice);
}
