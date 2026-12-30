// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{testutils::Logs, FromVal, IntoVal, String, Val};

/// A variable which is assigned a string literal on more than one path. The optimizer turned the
/// literals into slices, but the variable is a vector where the paths meet.
#[test]
fn literal_assigned_in_branch() {
    let src = build_solidity(
        r#"contract C {
            string stored;

            // if without else
            function level(uint32 amount) public returns (string memory) {
                string memory text = "low";
                if (amount > 10) {
                    text = "high";
                }
                return string.concat(text, "!");
            }

            // if with else, no value before
            function parity(uint32 amount) public returns (uint32) {
                string memory text;
                if (amount % 2 == 0) {
                    text = "even";
                } else {
                    text = "odd";
                }
                return uint32(bytes(text).length);
            }

            // conditional operator, nested
            function sign(int32 v) public returns (string memory) {
                string memory text = v < 0 ? "negative" : v == 0 ? "zero" : "positive";
                stored = text;
                return stored;
            }

            // the parameter is replaced on one path only
            function or_default(string memory name) public returns (string memory) {
                if (bytes(name).length == 0) {
                    name = "nobody";
                }
                return string.concat("hello ", name);
            }

            function log(bool ok) public {
                string memory text = ok ? "success" : "failure";
                print(text);
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    let text = |name: &str, arg: Val| {
        let res = src.invoke_contract(addr, name, vec![arg]);
        String::from_val(&src.env, &res).to_string()
    };

    assert_eq!(text("level", 10_u32.into_val(&src.env)), "low!");
    assert_eq!(text("level", 11_u32.into_val(&src.env)), "high!");

    for (arg, len) in [(4_u32, 4_u32), (5, 3)] {
        let res = src.invoke_contract(addr, "parity", vec![arg.into_val(&src.env)]);
        assert_eq!(u32::from_val(&src.env, &res), len);
    }

    assert_eq!(text("sign", (-3_i32).into_val(&src.env)), "negative");
    assert_eq!(text("sign", 0_i32.into_val(&src.env)), "zero");
    assert_eq!(text("sign", 9_i32.into_val(&src.env)), "positive");

    for (arg, expected) in [("", "hello nobody"), ("solang", "hello solang")] {
        let arg = String::from_str(&src.env, arg).into_val(&src.env);
        assert_eq!(text("or_default", arg), expected);
    }

    src.invoke_contract(addr, "log", vec![true.into_val(&src.env)]);
    assert!(src.env.logs().all().last().unwrap().contains("success"));
    src.invoke_contract(addr, "log", vec![false.into_val(&src.env)]);
    assert!(src.env.logs().all().last().unwrap().contains("failure"));
}

/// The paths also meet at the start of a loop, and a second variable can have the same literal.
#[test]
fn literal_assigned_in_loop() {
    let src = build_solidity(
        r#"contract C {
            function last(uint32 n) public returns (string memory) {
                string memory text = "none";
                for (uint32 i = 1; i <= n; i++) {
                    if (i % 3 == 0) {
                        text = "third";
                        continue;
                    }
                    text = "other";
                }
                return string.concat("<", text, ">");
            }

            function lengths(uint32 n) public returns (uint32) {
                uint32 sum = 0;
                bytes memory data = new bytes(2);
                for (uint32 i = 0; i < n; i++) {
                    sum = sum * 10 + uint32(data.length);
                    data = "abc";
                }
                return sum;
            }

            function copies(bool replace) public returns (string memory) {
                string memory a = "first";
                string memory b = a;
                if (replace) {
                    b = "second";
                }
                return string.concat(a, " ", b);
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    let text = |name: &str, arg: Val| {
        let res = src.invoke_contract(addr, name, vec![arg]);
        String::from_val(&src.env, &res).to_string()
    };

    assert_eq!(text("last", 0_u32.into_val(&src.env)), "<none>");
    assert_eq!(text("last", 2_u32.into_val(&src.env)), "<other>");
    assert_eq!(text("last", 3_u32.into_val(&src.env)), "<third>");
    assert_eq!(text("last", 4_u32.into_val(&src.env)), "<other>");

    let res = src.invoke_contract(addr, "lengths", vec![3_u32.into_val(&src.env)]);
    assert_eq!(u32::from_val(&src.env, &res), 233);

    assert_eq!(text("copies", false.into_val(&src.env)), "first first");
    assert_eq!(text("copies", true.into_val(&src.env)), "first second");
}
