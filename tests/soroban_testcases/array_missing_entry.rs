// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, SorobanEnv};
use soroban_sdk::{FromVal, IntoVal, Symbol, Val};

// Reading an array element behind a missing mapping entry returned the default value of the
// element, also if the index was out of bounds.

const SRC: &str = r#"contract C {
    struct S {
        uint64 n;
        uint64[] items;
        uint64[3] fixed_items;
    }

    mapping(uint64 => uint64[]) lists;
    mapping(uint64 => uint64[3]) triples;
    mapping(uint64 => S) records;
    mapping(uint64 => mapping(uint64 => uint64[])) nested;
    mapping(uint64 => uint64[2][]) pairs;

    function set_list() public {
        lists[1] = new uint64[](2);
        lists[1][1] = 7;
    }

    function set_triple() public {
        triples[1][2] = 8;
    }

    function set_item() public {
        records[1].items = new uint64[](1);
        records[1].items[0] = 9;
    }

    function set_deep() public {
        nested[1][1] = new uint64[](1);
        nested[1][1][0] = 10;
    }

    function list(uint64 k, uint64 i) public view returns (uint64) {
        return lists[k][i];
    }

    function triple(uint64 k, uint64 i) public view returns (uint64) {
        return triples[k][i];
    }

    function item(uint64 k, uint64 i) public view returns (uint64) {
        return records[k].items[i];
    }

    function fixed_item(uint64 k, uint64 i) public view returns (uint64) {
        return records[k].fixed_items[i];
    }

    function number(uint64 k) public view returns (uint64) {
        return records[k].n;
    }

    function deep(uint64 a, uint64 b, uint64 i) public view returns (uint64) {
        return nested[a][b][i];
    }

    function pair(uint64 k, uint64 i) public view returns (uint64) {
        return pairs[k][i][0];
    }

    function remove_and_read(uint64 k) public returns (uint64) {
        delete lists[k];
        return lists[k][1];
    }
}"#;

fn deploy() -> SorobanEnv {
    let runtime = build_solidity(SRC, |_| {});
    let addr = runtime.contracts.last().unwrap();
    for function in ["set_list", "set_triple", "set_item", "set_deep"] {
        runtime.invoke_contract(addr, function, vec![]);
    }
    runtime
}

#[test]
fn index_out_of_bounds_in_missing_entry() {
    let runtime = deploy();
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();
    let cases: [(&str, &[u64]); 10] = [
        ("list", &[5, 0]),
        ("list", &[1, 2]),
        ("triple", &[5, 3]),
        ("triple", &[1, 3]),
        ("item", &[5, 0]),
        ("fixed_item", &[5, 3]),
        ("deep", &[5, 1, 0]),
        ("deep", &[1, 5, 0]),
        ("pair", &[5, 0]),
        ("remove_and_read", &[1]),
    ];

    for (function, args) in cases {
        let name = Symbol::new(env, function);
        let vals = soroban_sdk::Vec::from_iter(env, args.iter().map(|arg| arg.into_val(env)));
        env.cost_estimate().budget().reset_unlimited();
        let res = env.try_invoke_contract::<Val, Val>(addr, &name, vals);
        assert!(res.is_err(), "{function} {args:?} returned {res:?}");
    }
}

#[test]
fn default_and_stored_values() {
    let runtime = deploy();
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();
    let cases: [(&str, &[u64], u64); 9] = [
        ("list", &[1, 1], 7),
        ("list", &[1, 0], 0),
        ("triple", &[1, 2], 8),
        ("triple", &[5, 2], 0),
        ("item", &[1, 0], 9),
        ("fixed_item", &[5, 2], 0),
        ("number", &[5], 0),
        ("deep", &[1, 1, 0], 10),
        ("fixed_item", &[1, 0], 0),
    ];

    for (function, args, expected) in cases {
        let vals: Vec<Val> = args.iter().map(|arg| arg.into_val(env)).collect();
        let res = runtime.invoke_contract(addr, function, vals);
        assert_eq!(u64::from_val(env, &res), expected, "{function} {args:?}");
    }
}
