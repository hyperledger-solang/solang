// SPDX-License-Identifier: Apache-2.0
use crate::build_solidity;
use soroban_sdk::testutils::Events as _;
use soroban_sdk::{FromVal, IntoVal, Map, Symbol, Val};

#[test]
fn emit_event_no_topics() {
    let src = build_solidity(
        r#"contract EventEmitter {
            event Transfer(uint64 value);
            function doTransfer(uint64 value) public {
                emit Transfer(value);
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(addr, "doTransfer", vec![42_u64.into_val(&src.env)]);

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 0);
    let expected_data: Val = 42_u64.into_val(&src.env);
    assert!(expected_data.shallow_eq(&data));
}

#[test]
fn emit_event_with_topic() {
    let src = build_solidity(
        r#"contract EventEmitter {
            event Transfer(uint64 indexed from, uint64 value);
            function doTransfer(uint64 from, uint64 value) public {
                emit Transfer(from, value);
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(
        addr,
        "doTransfer",
        vec![1_u64.into_val(&src.env), 42_u64.into_val(&src.env)],
    );

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 1);
    let expected_topic: Val = 1_u64.into_val(&src.env);
    assert!(expected_topic.shallow_eq(&topics.get(0).unwrap()));
    let expected_data: Val = 42_u64.into_val(&src.env);
    assert!(expected_data.shallow_eq(&data));
}

#[test]
fn emit_event_multiple_non_indexed_fields() {
    let src = build_solidity(
        r#"contract EventEmitter {
            event Transfer(uint64 first, uint32 second, bool third);
            function doTransfer(uint64 first, uint32 second, bool third) public {
                emit Transfer(first, second, third);
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(
        addr,
        "doTransfer",
        vec![11_u64.into_val(&src.env), 22_u32.into_val(&src.env), true.into_val(&src.env)],
    );

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 0);
    let values = soroban_sdk::Vec::<Val>::from_val(&src.env, &data);
    assert_eq!(values.len(), 3);
    assert_eq!(u64::from_val(&src.env, &values.get(0).unwrap()), 11);
    assert_eq!(u32::from_val(&src.env, &values.get(1).unwrap()), 22);
    assert!(bool::from_val(&src.env, &values.get(2).unwrap()));
}

#[test]
fn emit_event_indexed_and_multiple_non_indexed_fields() {
    let src = build_solidity(
        r#"contract EventEmitter {
            event Transfer(uint64 indexed id, uint64 first, uint32 second);
            function doTransfer(uint64 id, uint64 first, uint32 second) public {
                emit Transfer(id, first, second);
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(
        addr,
        "doTransfer",
        vec![1_u64.into_val(&src.env), 11_u64.into_val(&src.env), 22_u32.into_val(&src.env)],
    );

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 1);
    assert_eq!(u64::from_val(&src.env, &topics.get(0).unwrap()), 1);
    let values = soroban_sdk::Vec::<Val>::from_val(&src.env, &data);
    assert_eq!(values.len(), 2);
    assert_eq!(u64::from_val(&src.env, &values.get(0).unwrap()), 11);
    assert_eq!(u32::from_val(&src.env, &values.get(1).unwrap()), 22);
}

#[test]
fn emit_event_struct_data() {
    let src = build_solidity(
        r#"contract C {
            struct S { uint32 a; uint64 b; }
            event E(S s);

            function f() public {
                emit E(S(1, 2));
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(addr, "f", vec![]);

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 0);

    let map = Map::<Symbol, Val>::from_val(&src.env, &data);
    assert_eq!(map.len(), 2);
    let a = map.get(Symbol::new(&src.env, "a")).unwrap();
    let b = map.get(Symbol::new(&src.env, "b")).unwrap();
    assert_eq!(u32::from_val(&src.env, &a), 1);
    assert_eq!(u64::from_val(&src.env, &b), 2);
}

#[test]
fn emit_event_nested_struct_data() {
    let src = build_solidity(
        r#"contract C {
            struct Inner { uint32 x; }
            struct Outer { Inner inner; uint64 y; }
            event E(Outer o);

            function f() public {
                emit E(Outer(Inner(7), 9));
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(addr, "f", vec![]);

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 0);

    let outer = Map::<Symbol, Val>::from_val(&src.env, &data);
    assert_eq!(outer.len(), 2);
    let inner_val = outer.get(Symbol::new(&src.env, "inner")).unwrap();
    let inner = Map::<Symbol, Val>::from_val(&src.env, &inner_val);
    assert_eq!(
        u32::from_val(&src.env, &inner.get(Symbol::new(&src.env, "x")).unwrap()),
        7
    );
    assert_eq!(
        u64::from_val(&src.env, &outer.get(Symbol::new(&src.env, "y")).unwrap()),
        9
    );
}
