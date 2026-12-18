// SPDX-License-Identifier: Apache-2.0
use crate::build_solidity;
use soroban_sdk::testutils::Events as _;
use soroban_sdk::{FromVal, IntoVal, Val};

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
fn emit_event_two_data_fields() {
    let src = build_solidity(
        r#"contract C {
            event Pair(uint64 a, uint64 b);
            function go() public {
                emit Pair(1, 2);
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(addr, "go", vec![]);

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 0);

    let data_vec = soroban_sdk::Vec::<Val>::from_val(&src.env, &data);
    assert_eq!(data_vec.len(), 2);
    assert_eq!(u64::from_val(&src.env, &data_vec.get(0).unwrap()), 1);
    assert_eq!(u64::from_val(&src.env, &data_vec.get(1).unwrap()), 2);
}

#[test]
fn emit_event_indexed_and_multiple_data_fields() {
    let src = build_solidity(
        r#"contract C {
            event Record(uint64 indexed id, uint64 amount, bool active, uint32 tag);
            function go() public {
                emit Record(7, 100, true, 9);
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(addr, "go", vec![]);

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 1);
    assert_eq!(u64::from_val(&src.env, &topics.get(0).unwrap()), 7);

    let data_vec = soroban_sdk::Vec::<Val>::from_val(&src.env, &data);
    assert_eq!(data_vec.len(), 3);
    assert_eq!(u64::from_val(&src.env, &data_vec.get(0).unwrap()), 100);
    assert!(bool::from_val(&src.env, &data_vec.get(1).unwrap()));
    assert_eq!(u32::from_val(&src.env, &data_vec.get(2).unwrap()), 9);
}

#[test]
fn emit_event_zero_data_fields() {
    let src = build_solidity(
        r#"contract C {
            event Ping(uint64 indexed id);
            function go() public {
                emit Ping(5);
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    src.invoke_contract(addr, "go", vec![]);

    let events = src.env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 1);
    assert_eq!(u64::from_val(&src.env, &topics.get(0).unwrap()), 5);
    assert!(Val::from_payload(0).shallow_eq(&data));
}
