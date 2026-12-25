// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, compile_soroban};
use soroban_sdk::{FromVal, IntoVal, I256};

// https://github.com/hyperledger-solang/solang/issues/2000
#[test]
fn chained_compound_multiply_compiles() {
    // The first contract is the program from the issue. Strength reduce does not track what is
    // read from storage, so the same chain on a local variable is checked too.
    for src in [
        r#"contract C {
    int128 value;
    constructor(uint32 initial) {
        value *= value *= initial;
    }
}"#,
        r#"contract C {
    function f(uint32 initial) public returns (int128) {
        int128 value = initial;
        value *= value *= initial;
        return value;
    }
}"#,
    ] {
        let ns = compile_soroban(src);

        assert!(!ns.diagnostics.any_errors());
    }
}

#[test]
fn signed_multiply_chain() {
    let runtime = build_solidity(
        r#"contract math {
    function mul128(uint64 a, uint32 b, uint64 c) public returns (int128) {
        int128 x = a;
        int128 y = b;
        int128 z = c;
        int128 product = x * y * z;
        return product;
    }

    function mul256(uint128 a, uint64 b, uint128 c) public returns (int256) {
        int256 x = a;
        int256 y = b;
        int256 z = c;
        int256 product = x * y * z;
        return product;
    }

    // the result always fits into 64 bits
    function scale(uint32 a) public returns (int128) {
        int128 x = a;
        return x * 1000 * 1000;
    }
}"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for (a, b, c) in [
        (0, 7, 9),
        (3, 5, 7),
        (1 << 40, u32::MAX, 1 << 30),
        (u64::MAX, 1, 1u64 << 62),
    ] {
        let res = runtime.invoke_contract(
            addr,
            "mul128",
            vec![a.into_val(env), b.into_val(env), c.into_val(env)],
        );
        assert_eq!(
            i128::from_val(env, &res),
            a as i128 * b as i128 * c as i128,
            "{a} * {b} * {c}"
        );
    }

    for (a, b, c) in [(3, 5, 7), (1 << 70, 1 << 20, 1 << 30), (1 << 10, 0, 9)] {
        let res = runtime.invoke_contract(
            addr,
            "mul256",
            vec![
                u128::into_val(&a, env),
                u64::into_val(&b, env),
                u128::into_val(&c, env),
            ],
        );
        assert_eq!(
            I256::from_val(env, &res),
            I256::from_i128(env, a as i128 * b as i128 * c as i128),
            "{a} * {b} * {c}"
        );
    }

    for a in [0, 1, 12345, u32::MAX] {
        let res = runtime.invoke_contract(addr, "scale", vec![a.into_val(env)]);
        assert_eq!(i128::from_val(env, &res), a as i128 * 1_000_000, "{a}");
    }
}

#[test]
#[should_panic]
fn signed_multiply_chain_overflow() {
    let runtime = build_solidity(
        r#"contract math {
    function mul128(uint64 a, uint32 b, uint64 c) public returns (int128) {
        int128 x = a;
        int128 y = b;
        int128 z = c;
        return x * y * z;
    }
}"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    runtime.invoke_contract(
        addr,
        "mul128",
        vec![
            u64::MAX.into_val(env),
            u32::MAX.into_val(env),
            u64::MAX.into_val(env),
        ],
    );
}
