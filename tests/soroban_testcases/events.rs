// SPDX-License-Identifier: Apache-2.0
use crate::build_solidity;
use soroban_sdk::testutils::Events as _;
use soroban_sdk::{
    Bytes, FromVal, IntoVal, Map, String as SString, Symbol, Val, Vec as SVec, U256,
};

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
    // topic[0] is the event-name Symbol; there are no indexed fields.
    assert_eq!(topics.len(), 1);
    assert_eq!(
        Symbol::from_val(&src.env, &topics.get(0).unwrap()),
        Symbol::new(&src.env, "Transfer")
    );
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
    // topic[0] = event-name Symbol, topic[1] = indexed `from`.
    assert_eq!(topics.len(), 2);
    assert_eq!(
        Symbol::from_val(&src.env, &topics.get(0).unwrap()),
        Symbol::new(&src.env, "Transfer")
    );
    let expected_topic: Val = 1_u64.into_val(&src.env);
    assert!(expected_topic.shallow_eq(&topics.get(1).unwrap()));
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
    // topic[0] = event-name Symbol "E"; no indexed fields.
    assert_eq!(topics.len(), 1);
    assert_eq!(
        Symbol::from_val(&src.env, &topics.get(0).unwrap()),
        Symbol::new(&src.env, "E")
    );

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
    // topic[0] = event-name Symbol "E"; no indexed fields.
    assert_eq!(topics.len(), 1);
    assert_eq!(
        Symbol::from_val(&src.env, &topics.get(0).unwrap()),
        Symbol::new(&src.env, "E")
    );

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
    // topic[0] = event-name Symbol "E"; no indexed fields.
    assert_eq!(topics.len(), 1);
    assert_eq!(
        Symbol::from_val(&src.env, &topics.get(0).unwrap()),
        Symbol::new(&src.env, "E")
    );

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
    // topic[0] = event-name Symbol "Ping"; no indexed fields. With no non-indexed
    // fields, the data is an empty Map (uniform data_format = "map"), not VOID.
    assert_eq!(topics.len(), 1);
    assert_eq!(
        Symbol::from_val(&src.env, &topics.get(0).unwrap()),
        Symbol::new(&src.env, "Ping")
    );
    assert_eq!(Map::<Symbol, Val>::from_val(&src.env, &data).len(), 0);

    src.invoke_contract(addr, "g", vec![7_u64.into_val(&src.env)]);
    let events = src.env.events().all();
    let (_, topics, data) = events.last().unwrap();
    // topic[0] = event-name Symbol "PingTopic", topic[1] = indexed `who`.
    assert_eq!(topics.len(), 2);
    assert_eq!(
        Symbol::from_val(&src.env, &topics.get(0).unwrap()),
        Symbol::new(&src.env, "PingTopic")
    );
    let expected_topic: Val = 7_u64.into_val(&src.env);
    assert!(expected_topic.shallow_eq(&topics.get(1).unwrap()));
    // The lone field is indexed, so there are no non-indexed fields: empty Map.
    assert_eq!(Map::<Symbol, Val>::from_val(&src.env, &data).len(), 0);
}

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
    // topic[0] = event-name Symbol "E"; no indexed fields.
    assert_eq!(topics.len(), 1);
    assert_eq!(
        Symbol::from_val(&src.env, &topics.get(0).unwrap()),
        Symbol::new(&src.env, "E")
    );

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

#[test]
fn emit_event_identity_topic() {
    let src = build_solidity(
        r#"contract Identity {
            event Transfer(uint64 indexed from, uint64 indexed to, uint64 value);
            event Approval(uint64 indexed owner, uint64 indexed spender, uint64 value);
            function t(uint64 to, uint64 v) public { emit Transfer(1, to, v); }
            function a(uint64 sp, uint64 v) public { emit Approval(1, sp, v); }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();

    src.invoke_contract(
        addr,
        "t",
        vec![2_u64.into_val(&src.env), 9_u64.into_val(&src.env)],
    );
    let events = src.env.events().all();
    let (_, topics, _) = events.last().unwrap();
    // topic[0] = "Transfer", then the two indexed addresses.
    assert_eq!(topics.len(), 3);
    assert_eq!(
        Symbol::from_val(&src.env, &topics.get(0).unwrap()),
        Symbol::new(&src.env, "Transfer")
    );

    src.invoke_contract(
        addr,
        "a",
        vec![3_u64.into_val(&src.env), 9_u64.into_val(&src.env)],
    );
    let events = src.env.events().all();
    let (_, topics, _) = events.last().unwrap();
    assert_eq!(topics.len(), 3);
    assert_eq!(
        Symbol::from_val(&src.env, &topics.get(0).unwrap()),
        Symbol::new(&src.env, "Approval")
    );
}

#[test]
fn emit_event_anonymous() {
    let src = build_solidity(
        r#"contract Anon {
            event A(uint64 indexed id) anonymous;
            function f(uint64 id) public { emit A(id); }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(addr, "f", vec![7_u64.into_val(&src.env)]);

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, _) = events.get(0).unwrap();
    // No name topic: the lone topic is the indexed `id`.
    assert_eq!(topics.len(), 1);
    let expected_topic: Val = 7_u64.into_val(&src.env);
    assert!(expected_topic.shallow_eq(&topics.get(0).unwrap()));
}

#[test]
fn emit_event_anonymous_no_topics() {
    let src = build_solidity(
        r#"contract Anon {
            event A(uint64 value) anonymous;
            function f(uint64 v) public { emit A(v); }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(addr, "f", vec![5_u64.into_val(&src.env)]);

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 0);
    let map = Map::<Symbol, Val>::from_val(&src.env, &data);
    assert_eq!(
        u64::from_val(&src.env, &map.get(Symbol::new(&src.env, "value")).unwrap()),
        5
    );
}

#[test]
fn emit_event_string_bytes_data() {
    let src = build_solidity(
        r#"contract StrBytes {
            event E(string s, bytes b);
            function f() public { emit E("hello", hex"010203"); }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(addr, "f", vec![]);

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 1);

    let map = Map::<Symbol, Val>::from_val(&src.env, &data);
    assert_eq!(map.len(), 2);
    let s = SString::from_val(&src.env, &map.get(Symbol::new(&src.env, "s")).unwrap());
    assert_eq!(s.to_string(), "hello");
    let b = Bytes::from_val(&src.env, &map.get(Symbol::new(&src.env, "b")).unwrap());
    assert_eq!(b, Bytes::from_slice(&src.env, &[1, 2, 3]));
}

#[test]
fn emit_event_array_data() {
    let src = build_solidity(
        r#"contract ArrData {
            event E(uint64[] xs, uint64 n);
            function f(uint64[] memory xs) public { emit E(xs, 2); }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    let xs: SVec<u64> = SVec::from_array(&src.env, [10u64, 20, 30]);
    src.invoke_contract(addr, "f", vec![xs.into_val(&src.env)]);

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 1);

    let map = Map::<Symbol, Val>::from_val(&src.env, &data);
    assert_eq!(map.len(), 2);
    let got = SVec::<u64>::from_val(&src.env, &map.get(Symbol::new(&src.env, "xs")).unwrap());
    assert_eq!(got, SVec::from_array(&src.env, [10u64, 20, 30]));
    assert_eq!(
        u64::from_val(&src.env, &map.get(Symbol::new(&src.env, "n")).unwrap()),
        2
    );
}

#[test]
fn emit_event_wide_int_data() {
    let src = build_solidity(
        r#"contract Wide {
            event E(uint128 a, uint256 b, bool flag);
            function f() public {
                emit E(340282366920938463463374607431768211455, 123456789, true);
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(addr, "f", vec![]);

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 1);

    let map = Map::<Symbol, Val>::from_val(&src.env, &data);
    assert_eq!(map.len(), 3);
    assert_eq!(
        u128::from_val(&src.env, &map.get(Symbol::new(&src.env, "a")).unwrap()),
        u128::MAX
    );
    assert_eq!(
        U256::from_val(&src.env, &map.get(Symbol::new(&src.env, "b")).unwrap()),
        U256::from_u32(&src.env, 123456789)
    );
    assert!(bool::from_val(
        &src.env,
        &map.get(Symbol::new(&src.env, "flag")).unwrap()
    ));
}

#[test]
fn emit_event_only_topics_data_is_empty_map() {
    let src = build_solidity(
        r#"contract OnlyTopics {
            event Signal(uint64 indexed a, uint64 indexed b);
            function f() public { emit Signal(1, 2); }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(addr, "f", vec![]);

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 3);
    assert_eq!(
        Symbol::from_val(&src.env, &topics.get(0).unwrap()),
        Symbol::new(&src.env, "Signal")
    );
    // All fields are indexed, so the data is an empty Map, not VOID.
    assert_eq!(Map::<Symbol, Val>::from_val(&src.env, &data).len(), 0);
}
