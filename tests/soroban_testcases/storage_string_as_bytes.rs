// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, String, Vec};

/// `bytes(s)[i] = value`, `bytes(s).push()` and `bytes(s).pop()` change the string in storage
#[test]
fn state_variable() {
    let runtime = build_solidity(
        r#"contract Text {
            string text = "hello";

            function change() public returns (string memory) {
                bytes(text)[0] = 0x4a;
                bytes(text)[4] |= 0x10;
                return text;
            }

            function push() public returns (string memory) {
                text = "";
                bytes(text).push(0x6f);
                bytes(text).push();
                bytes(text)[1] = 0x6b;
                return text;
            }

            function pop() public returns (string memory) {
                text = "world";
                while (bytes(text).length > 2) {
                    bytes(text).pop();
                }
                return text;
            }

            // The new byte is evaluated before the string is changed
            function next() internal returns (bytes1) {
                text = "other";
                return 0x21;
            }

            function push_next() public returns (string memory) {
                bytes(text).push(next());
                return text;
            }

            // A copy in memory does not change the string
            function copy() public returns (string memory) {
                text = "abc";
                bytes memory data = bytes(text);
                data[0] = 0x41;
                bytes(text)[1] = 0x42;
                return string.concat(text, string(data));
            }

            function change_reference(string storage value) internal {
                bytes(value)[0] = 0x43;
            }

            function reference() public returns (string memory) {
                text = "abc";
                change_reference(text);
                return text;
            }

            function out_of_bounds() public {
                text = "abc";
                bytes(text)[3] = 0x41;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    for (function, expected) in [
        ("change", "Jell\x7f"),
        ("push", "ok"),
        ("pop", "wo"),
        ("push_next", "other!"),
        ("copy", "aBcAbc"),
        ("reference", "Cbc"),
    ] {
        let res = runtime.invoke_contract(addr, function, vec![]);
        assert_eq!(
            String::from_val(env, &res),
            String::from_str(env, expected),
            "{function}()"
        );
    }

    runtime.invoke_contract_expect_error(addr, "out_of_bounds", vec![]);
}

/// The same for strings in arrays, mappings and structs. The index is evaluated once.
#[test]
fn nested() {
    let runtime = build_solidity(
        r#"contract Texts {
            struct Person {
                uint64 id;
                string name;
            }

            string[] list;
            mapping(uint64 => string) names;
            mapping(uint64 => Person[]) persons;
            uint64 calls;

            function next() internal returns (uint64) {
                return calls++;
            }

            function run() public returns (string[] memory) {
                list.push("one");
                list.push("two");
                bytes(list[next()])[0] = 0x4f;
                bytes(list[next()]).push(0x21);

                names[7] = "seven";
                bytes(names[7]).pop();
                bytes(names[8]).push(0x38);
                list.push(names[7]);
                list.push(names[8]);

                persons[1].push(Person(5, "ann"));
                bytes(persons[1][0].name)[0] = 0x41;
                list.push(persons[1][0].name);

                require(calls == 2 && persons[1][0].id == 5);
                return list;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "run", vec![]);
    let expected = ["One", "two!", "seve", "8", "Ann"].map(|s| String::from_str(env, s));
    assert_eq!(
        Vec::<String>::from_val(env, &res),
        Vec::from_array(env, expected)
    );
}
