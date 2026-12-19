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
    // Non-indexed fields are packed into a Map keyed by field name (uniform
    // data_format = "map"), so a single `value` field becomes Map { value: 42 }.
    let map = Map::<Symbol, Val>::from_val(&src.env, &data);
    assert_eq!(map.len(), 1);
    let value = map.get(Symbol::new(&src.env, "value")).unwrap();
    assert_eq!(u64::from_val(&src.env, &value), 42);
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
    // The lone non-indexed `value` field is packed into Map { value: 42 }.
    let map = Map::<Symbol, Val>::from_val(&src.env, &data);
    assert_eq!(map.len(), 1);
    let value = map.get(Symbol::new(&src.env, "value")).unwrap();
    assert_eq!(u64::from_val(&src.env, &value), 42);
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

    // The non-indexed struct field `s` is wrapped: data = Map { s: Map{a, b} }.
    let outer = Map::<Symbol, Val>::from_val(&src.env, &data);
    assert_eq!(outer.len(), 1);
    let s_val = outer.get(Symbol::new(&src.env, "s")).unwrap();
    let map = Map::<Symbol, Val>::from_val(&src.env, &s_val);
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

    // The non-indexed struct field `o` is wrapped: data = Map { o: Map{inner, y} }.
    let data_map = Map::<Symbol, Val>::from_val(&src.env, &data);
    assert_eq!(data_map.len(), 1);
    let o_val = data_map.get(Symbol::new(&src.env, "o")).unwrap();
    let outer = Map::<Symbol, Val>::from_val(&src.env, &o_val);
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

// Phase 1 (P1): every non-indexed field must survive, packed into one data Map.
#[test]
fn emit_event_multiple_data_fields() {
    let src = build_solidity(
        r#"contract MultiData {
            event E(uint64 a, uint64 b, bool c);
            function f() public { emit E(1, 2, true); }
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
    assert_eq!(map.len(), 3);
    assert_eq!(
        u64::from_val(&src.env, &map.get(Symbol::new(&src.env, "a")).unwrap()),
        1
    );
    assert_eq!(
        u64::from_val(&src.env, &map.get(Symbol::new(&src.env, "b")).unwrap()),
        2
    );
    assert!(bool::from_val(
        &src.env,
        &map.get(Symbol::new(&src.env, "c")).unwrap()
    ));
}

// Phase 1 (P2): an event with no non-indexed fields emits Val::VOID, not a
// numeric sentinel; a topic-only event still carries its topic.
#[test]
fn emit_event_no_data() {
    let src = build_solidity(
        r#"contract NoData {
            event Ping();
            event PingTopic(uint64 indexed who);
            function f() public { emit Ping(); }
            function g(uint64 a) public { emit PingTopic(a); }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();

    src.invoke_contract(addr, "f", vec![]);
    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 0);
    assert!(Val::VOID.to_val().shallow_eq(&data));

    src.invoke_contract(addr, "g", vec![7_u64.into_val(&src.env)]);
    let events = src.env.events().all();
    let (_, topics, data) = events.last().unwrap();
    assert_eq!(topics.len(), 1);
    let expected_topic: Val = 7_u64.into_val(&src.env);
    assert!(expected_topic.shallow_eq(&topics.get(0).unwrap()));
    assert!(Val::VOID.to_val().shallow_eq(&data));
}

// Phase 1 (P1 × #2080): a struct field and a trailing scalar must both appear in
// the data Map — the trailing scalar must not be dropped.
#[test]
fn emit_event_struct_and_scalar() {
    let src = build_solidity(
        r#"contract StructAndScalar {
            struct S { uint32 a; uint64 b; }
            event E(S s, uint64 x);
            function f() public { emit E(S(1, 2), 9); }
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
    let s = Map::<Symbol, Val>::from_val(&src.env, &map.get(Symbol::new(&src.env, "s")).unwrap());
    assert_eq!(
        u32::from_val(&src.env, &s.get(Symbol::new(&src.env, "a")).unwrap()),
        1
    );
    assert_eq!(
        u64::from_val(&src.env, &s.get(Symbol::new(&src.env, "b")).unwrap()),
        2
    );
    assert_eq!(
        u64::from_val(&src.env, &map.get(Symbol::new(&src.env, "x")).unwrap()),
        9
    );
}
