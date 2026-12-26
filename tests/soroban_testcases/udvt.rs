// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::testutils::Logs;
use soroban_sdk::{FromVal, IntoVal};

#[test]
fn user_defined_value_types_cross_the_boundary() {
    let runtime = build_solidity(
        r#"type Price is int128;
        contract C {
            Price saved;
            function echo(Price p) public pure returns (Price) { return p; }
            function double(Price p) public pure returns (Price) {
                return Price.wrap(Price.unwrap(p) * 2);
            }
            function save(Price p) public { saved = p; }
            function load() public view returns (Price) { return saved; }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "echo", vec![(-7_i128).into_val(env)]);
    assert_eq!(i128::from_val(env, &res), -7);

    let res = runtime.invoke_contract(addr, "double", vec![21_i128.into_val(env)]);
    assert_eq!(i128::from_val(env, &res), 42);

    runtime.invoke_contract(addr, "save", vec![5_i128.into_val(env)]);
    let res = runtime.invoke_contract(addr, "load", vec![]);
    assert_eq!(i128::from_val(env, &res), 5);
}

#[test]
fn mapping_with_user_defined_value_type_defaults_to_zero() {
    let runtime = build_solidity(
        r#"type Balance is uint64;
        contract C {
            mapping(uint64 => Balance) balances;
            function get(uint64 k) public view returns (uint64) {
                return Balance.unwrap(balances[k]);
            }
            function set(uint64 k, uint64 v) public {
                balances[k] = Balance.wrap(v);
            }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    // A key that was never set reads back as the zero default.
    let res = runtime.invoke_contract(addr, "get", vec![7_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 0);

    runtime.invoke_contract(addr, "set", vec![7_u64.into_val(env), 42_u64.into_val(env)]);
    let res = runtime.invoke_contract(addr, "get", vec![7_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 42);
}

#[test]
fn format_unwrapped_user_defined_value_type() {
    let runtime = build_solidity(
        r#"type Price is uint64;
        contract C {
            function show(uint64 x) public returns (uint64) {
                Price p = Price.wrap(x);
                print("price:{}".format(Price.unwrap(p)));
                return x;
            }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "show", vec![42_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 42);

    let logs = env.logs().all();
    assert!(logs[0].contains("price:42"));
}
