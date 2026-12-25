// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, I256};

/// A negative value of which only the sign is known was taken for -1, so the second multiply was
/// done with 64 bits.
#[test]
fn multiply_negative_intermediate_result() {
    let runtime = build_solidity(
        r#"contract math {
    function debt(uint32 amount, uint32 price) public returns (int128) {
        int128 x = amount;
        int128 y = price;
        return x * -5 * y;
    }

    function debt_unchecked(uint32 amount, uint32 price) public returns (int128) {
        int128 x = amount;
        int128 y = price;
        unchecked {
            return x * -5 * y;
        }
    }
}"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for name in ["debt_unchecked", "debt"] {
        for (amount, price) in [
            (0u32, 7u32),
            (3, 7),
            (2_000_000_000, 1_000_000_000),
            (u32::MAX, u32::MAX),
        ] {
            let res = runtime.invoke_contract(
                addr,
                name,
                vec![amount.into_val(env), price.into_val(env)],
            );
            assert_eq!(
                i128::from_val(env, &res),
                amount as i128 * -5 * price as i128,
                "{name} {amount} {price}"
            );
        }
    }
}

/// With exact signed bounds, this product no longer fits into the type at compile time. The pass
/// must then treat it as unknown.
#[test]
fn multiply_wide_negative_intermediate_result() {
    let runtime = build_solidity(
        r#"contract math {
    function scaled(uint64 a, uint64 b) public returns (int128) {
        int128 x = a;
        int128 y = b;
        int128 product = x * -3 * y;
        return product;
    }
}"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for (a, b) in [(0u64, 7u64), (3, 7), (1 << 60, 1 << 60)] {
        let res = runtime.invoke_contract(addr, "scaled", vec![a.into_val(env), b.into_val(env)]);
        assert_eq!(
            i128::from_val(env, &res),
            a as i128 * -3 * b as i128,
            "{a} {b}"
        );
    }
}

/// A signed comparison with an unknown value was taken for always true.
#[test]
fn multiply_after_signed_branch() {
    let runtime = build_solidity(
        r#"contract math {
    function gt(int256 x, uint32 z) public returns (int256) {
        int256 y = 1 << 100;
        if (x > -5) {
            y = 1;
        }
        return y * z;
    }
}"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for x in [-6i128, -5, -4, 0, 5] {
        let res = runtime.invoke_contract(
            addr,
            "gt",
            vec![I256::from_i128(env, x).into_val(env), 3u32.into_val(env)],
        );
        let expected = if x > -5 { 3 } else { 3i128 << 100 };
        assert_eq!(
            I256::from_val(env, &res),
            I256::from_i128(env, expected),
            "{x}"
        );
    }
}
