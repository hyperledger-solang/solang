// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, SorobanEnv};
use soroban_sdk::{FromVal, IntoVal, Val};

// The length of an array with a fixed length, or of a `bytesN`, is known. If it is inside of a struct
// or a nested array in contract storage, then `.length` trapped or the compiler panicked.

fn call(runtime: &SorobanEnv, function: &str) -> u64 {
    let addr = runtime.contracts.last().unwrap();
    let res: Val = runtime.invoke_contract(addr, function, vec![]);

    u64::from_val(&runtime.env, &res)
}

#[test]
fn member_of_a_struct() {
    let runtime = build_solidity(
        r#"contract Game {
            struct State {
                uint64 round;
                uint64[3] scores;
                address[2] players;
                bytes12 name;
            }

            struct Match {
                State state;
                uint64[2][4] sets;
            }

            State state;
            Match game;

            function sum() public returns (uint64 res) {
                for (uint32 i = 0; i < state.scores.length; i++) {
                    state.scores[i] = i + 1;
                }

                for (uint32 i = 0; i < state.scores.length; i++) {
                    res = res * 10 + state.scores[i];
                }
            }

            function players() public view returns (uint64) {
                return uint64(state.players.length);
            }

            function name() public view returns (uint64) {
                return uint64(state.name.length);
            }

            function nested() public view returns (uint64) {
                return uint64(
                    game.state.scores.length * 100 + game.sets.length * 10 + game.sets[3].length
                );
            }

            function pointer() public view returns (uint64) {
                State storage s = state;
                return uint64(s.scores.length);
            }
        }"#,
        |_| {},
    );

    assert_eq!(call(&runtime, "sum"), 123);
    assert_eq!(call(&runtime, "players"), 2);
    assert_eq!(call(&runtime, "name"), 12);
    assert_eq!(call(&runtime, "nested"), 342);
    assert_eq!(call(&runtime, "pointer"), 3);
}

#[test]
fn struct_in_an_array_or_mapping() {
    let runtime = build_solidity(
        r#"contract C {
            struct S {
                uint64 a;
                uint64[5] x;
            }

            S[] list;
            mapping(uint64 => S) map;
            mapping(uint64 => S[2]) pairs;
            mapping(uint64 => uint64[3][]) rows;
            uint64 count;

            function add() public returns (uint64) {
                list.push();
                return uint64(list.length);
            }

            function next() internal returns (uint64) {
                count += 1;
                return count;
            }

            function in_array(uint64 i) public view returns (uint64) {
                return uint64(list[i].x.length);
            }

            // An entry of a mapping which was never set has the same length
            function in_mapping() public view returns (uint64) {
                return uint64(map[7].x.length);
            }

            // Without a struct
            function in_nested_array(uint64 i) public returns (uint64) {
                rows[2].push();
                return uint64(rows[2][i].length);
            }

            // The index is evaluated once
            function in_both() public returns (uint64) {
                return uint64(pairs[3][next()].x.length) * 10 + count;
            }
        }"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();
    assert_eq!(call(&runtime, "add"), 1);
    assert_eq!(call(&runtime, "add"), 2);

    let res = runtime.invoke_contract(addr, "in_array", vec![1_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 5);

    // The index is still checked
    runtime.invoke_contract_expect_error(addr, "in_array", vec![2_u64.into_val(env)]);

    let res = runtime.invoke_contract(addr, "in_nested_array", vec![0_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 3);
    runtime.invoke_contract_expect_error(addr, "in_nested_array", vec![5_u64.into_val(env)]);

    assert_eq!(call(&runtime, "in_mapping"), 5);
    assert_eq!(call(&runtime, "in_both"), 51);
}
