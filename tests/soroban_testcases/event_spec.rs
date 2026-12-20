// SPDX-License-Identifier: Apache-2.0

use crate::build_wasm;
use soroban_sdk::xdr::{
    Limited, Limits, ReadXdr, ScSpecEntry, ScSpecEventDataFormat, ScSpecEventParamLocationV0,
    ScSpecEventV0, ScSpecTypeDef,
};

fn spec_entries(wasm: &[u8]) -> std::vec::Vec<ScSpecEntry> {
    let section = wasmparser::Parser::new(0)
        .parse_all(wasm)
        .find_map(|payload| match payload.unwrap() {
            wasmparser::Payload::CustomSection(c) if c.name() == "contractspecv0" => {
                Some(c.data().to_vec())
            }
            _ => None,
        })
        .expect("contractspecv0 section");

    let mut reader = Limited::new(section.as_slice(), Limits::none());
    ScSpecEntry::read_xdr_iter(&mut reader)
        .map(|e| e.unwrap())
        .collect()
}

fn event<'a>(entries: &'a [ScSpecEntry], name: &str) -> &'a ScSpecEventV0 {
    entries
        .iter()
        .find_map(|e| match e {
            ScSpecEntry::EventV0(ev) if ev.name.to_utf8_string_lossy() == name => Some(ev),
            _ => None,
        })
        .unwrap_or_else(|| panic!("event {name} not in spec"))
}

fn has_struct(entries: &[ScSpecEntry], name: &str) -> bool {
    entries.iter().any(|e| match e {
        ScSpecEntry::UdtStructV0(s) => s.name.to_utf8_string_lossy() == name,
        _ => false,
    })
}

fn event_names(entries: &[ScSpecEntry]) -> std::vec::Vec<String> {
    entries
        .iter()
        .filter_map(|e| match e {
            ScSpecEntry::EventV0(ev) => Some(ev.name.to_utf8_string_lossy()),
            _ => None,
        })
        .collect()
}

#[test]
fn event_spec_topics_and_data() {
    let (wasm, _) = build_wasm(
        r#"contract C {
            event Transfer(uint64 indexed from, uint64 indexed to, uint64 value, bool ok);
            function f() public { emit Transfer(1, 2, 3, true); }
        }"#,
    );

    let entries = spec_entries(&wasm);
    let ev = event(&entries, "Transfer");

    // topic[0] is the verbatim event name (matches the runtime emitter).
    assert_eq!(ev.prefix_topics.len(), 1);
    assert_eq!(ev.prefix_topics[0].to_utf8_string_lossy(), "Transfer");

    // Non-indexed fields are packed into a Map.
    assert_eq!(ev.data_format, ScSpecEventDataFormat::Map);

    // Every field is described in declaration order with its location/type.
    assert_eq!(ev.params.len(), 4);
    let p: Vec<_> = ev
        .params
        .iter()
        .map(|p| (p.name.to_utf8_string_lossy(), p.location, p.type_.clone()))
        .collect();
    assert_eq!(
        p,
        vec![
            (
                "from".into(),
                ScSpecEventParamLocationV0::TopicList,
                ScSpecTypeDef::U64
            ),
            (
                "to".into(),
                ScSpecEventParamLocationV0::TopicList,
                ScSpecTypeDef::U64
            ),
            (
                "value".into(),
                ScSpecEventParamLocationV0::Data,
                ScSpecTypeDef::U64
            ),
            (
                "ok".into(),
                ScSpecEventParamLocationV0::Data,
                ScSpecTypeDef::Bool
            ),
        ]
    );
}

#[test]
fn event_spec_anonymous_has_no_prefix_topic() {
    let (wasm, _) = build_wasm(
        r#"contract C {
            event A(uint64 indexed id) anonymous;
            function f(uint64 id) public { emit A(id); }
        }"#,
    );

    let entries = spec_entries(&wasm);
    let ev = event(&entries, "A");
    // Anonymous events carry no name topic, so the prefix is empty.
    assert_eq!(ev.prefix_topics.len(), 0);
    assert_eq!(ev.params.len(), 1);
    assert_eq!(ev.params[0].location, ScSpecEventParamLocationV0::TopicList);
}

#[test]
fn event_spec_struct_only_in_event_is_defined() {
    let (wasm, _) = build_wasm(
        r#"contract C {
            struct S { uint32 a; uint64 b; }
            event E(S s);
            function f() public { emit E(S(1, 2)); }
        }"#,
    );

    let entries = spec_entries(&wasm);
    let ev = event(&entries, "E");

    assert_eq!(ev.params.len(), 1);
    match &ev.params[0].type_ {
        ScSpecTypeDef::Udt(u) => assert_eq!(u.name.to_utf8_string_lossy(), "S"),
        other => panic!("expected Udt(S), got {other:?}"),
    }

    assert!(
        has_struct(&entries, "S"),
        "struct S used only in an event must still be in the spec"
    );
}

#[test]
fn event_spec_scoped_to_contract() {
    let (wasm, _) = build_wasm(
        r#"contract A {
            event AlphaEvent(uint64 value);
            function f() public { emit AlphaEvent(1); }
        }
        contract B {
            event BetaEvent(uint64 value);
            function g() public { emit BetaEvent(2); }
        }"#,
    );

    let entries = spec_entries(&wasm);
    assert_eq!(event_names(&entries), vec!["AlphaEvent".to_string()]);
}

#[test]
fn event_spec_overloaded_event_emitted_once() {
    let (wasm, _) = build_wasm(
        r#"contract C {
            event Ping(uint64 value);
            function f() public { emit Ping(1); }
            function g() public { emit Ping(2); }
        }"#,
    );

    let entries = spec_entries(&wasm);
    assert_eq!(event_names(&entries), vec!["Ping".to_string()]);
}
