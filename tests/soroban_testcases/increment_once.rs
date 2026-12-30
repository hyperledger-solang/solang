// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::FromVal;

/// The index of `array[i++]++` must be evaluated once. The expected values are the results on Ethereum.
#[test]
fn index_with_side_effect() {
    let runtime = build_solidity(
        r#"contract C {
            struct Item { uint32 id; uint32 count; }

            uint32 calls;

            function next() internal returns (uint32) {
                calls += 1;
                return calls;
            }

            function pass(uint32[] memory list) internal returns (uint32[] memory) {
                calls += 1;
                return list;
            }

            function post_increment() public returns (uint32, uint32, uint32) {
                uint32[] memory list = new uint32[](4);
                uint32 i = 0;
                list[i++]++;
                return (list[0], list[1], i);
            }

            function post_decrement() public returns (uint32, uint32, uint32) {
                uint32[3] memory list = [uint32(5), 6, 7];
                uint32 i = 0;
                uint32 old = list[i++]--;
                return (list[0] * 10 + list[1], old, i);
            }

            function pre_increment() public returns (uint32, uint32, uint32) {
                calls = 0;
                uint32[] memory list = new uint32[](4);
                uint32 value = ++list[next()];
                return (list[1] * 10 + list[2], value, calls);
            }

            function pre_decrement() public returns (uint32, uint32, uint32) {
                calls = 0;
                uint32[3] memory list = [uint32(5), 6, 7];
                uint32 value = --list[next()];
                return (list[1] * 10 + list[2], value, calls);
            }

            function member() public returns (uint32, uint32, uint32) {
                calls = 0;
                Item[] memory items = new Item[](4);
                items[next()].count++;
                return (items[1].count, items[2].count, calls);
            }

            function nested() public returns (uint32, uint32, uint32) {
                uint32[][] memory rows = new uint32[][](3);
                for (uint32 row = 0; row < 3; row++) {
                    rows[row] = new uint32[](2);
                }
                uint32 i = 0;
                rows[i++][i]++;
                return (rows[0][1], rows[1][1], i);
            }

            function call() public returns (uint32, uint32, uint32) {
                calls = 0;
                uint32[] memory list = new uint32[](2);
                pass(list)[1]++;
                return (list[0], list[1], calls);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();

    for (function, expected) in [
        ("post_increment", (1, 0, 1)),
        ("post_decrement", (46, 5, 1)),
        ("pre_increment", (10, 1, 1)),
        ("pre_decrement", (57, 5, 1)),
        ("member", (1, 0, 1)),
        ("nested", (1, 0, 1)),
        ("call", (0, 1, 1)),
    ] {
        let res = runtime.invoke_contract(addr, function, vec![]);
        let res = <(u32, u32, u32)>::from_val(&runtime.env, &res);
        assert_eq!(res, expected, "{function}");
    }
}
