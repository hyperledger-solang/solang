// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, SorobanEnv};
use soroban_sdk::{Error, FromVal, IntoVal, Symbol, Val, Vec as SorobanVec};

fn assert_reverts(runtime: &SorobanEnv, name: &str, args: &[Val]) {
    let env = &runtime.env;
    env.cost_estimate().budget().reset_unlimited();
    let res = env.try_invoke_contract::<Val, Error>(
        runtime.contracts.last().unwrap(),
        &Symbol::new(env, name),
        SorobanVec::from_slice(env, args),
    );
    assert!(res.is_err(), "{name} should revert, got {res:?}");
}

/// The result of `b ** e` has the type of `b`, whatever the type of `e` is.
#[test]
fn result_has_type_of_base() {
    let runtime = build_solidity(
        r#"contract C {
            function wrapping(uint8 b, uint32 e) public pure returns (uint64) {
                unchecked { return b ** e; }
            }

            function checked(uint8 b, uint32 e) public pure returns (uint64) {
                return b ** e;
            }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    for (b, e, expected) in [
        (2u32, 8u32, 0u64),
        (2, 7, 128),
        (3, 6, 217), // 729 % 256
        (255, 2, 1),
        (7, 0, 1),
        (0, 0, 1),
        (2, 256, 0),
    ] {
        let res = runtime.invoke_contract(addr, "wrapping", vec![b.into_val(env), e.into_val(env)]);
        assert_eq!(u64::from_val(env, &res), expected, "wrapping({b}, {e})");
    }

    for (b, e, expected) in [(2u32, 7u32, 128u64), (15, 2, 225), (1, 1000, 1), (0, 0, 1)] {
        let res = runtime.invoke_contract(addr, "checked", vec![b.into_val(env), e.into_val(env)]);
        assert_eq!(u64::from_val(env, &res), expected, "checked({b}, {e})");
    }

    for (b, e) in [(2u32, 8u32), (16, 2), (2, 256)] {
        assert_reverts(&runtime, "checked", &[b.into_val(env), e.into_val(env)]);
    }
}

/// The exponent can be wider than the base, and must not be truncated.
#[test]
fn exponent_wider_than_result() {
    let runtime = build_solidity(
        r#"contract C {
            function wrapping(uint32 b, uint64 e) public pure returns (uint32) {
                unchecked { return b ** e; }
            }

            function checked(uint32 b, uint64 e) public pure returns (uint32) {
                return b ** uint256(e);
            }

            function literal(uint32 b) public pure returns (uint32) {
                unchecked { return b ** (100 + 200); }
            }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    for (name, b, e, expected) in [
        ("wrapping", 3u32, 20u64, 3486784401u32),
        ("wrapping", 2, 1 << 32, 0),
        ("wrapping", 3, 21, 1870418611), // 3**21 % 2**32
        ("checked", 3, 20, 3486784401),
        ("checked", 1, 1 << 32, 1),
    ] {
        let res = runtime.invoke_contract(addr, name, vec![b.into_val(env), e.into_val(env)]);
        assert_eq!(u32::from_val(env, &res), expected, "{name}({b}, {e})");
    }

    for (b, expected) in [(1u32, 1u32), (2, 0), (3, 3697026673)] {
        let res = runtime.invoke_contract(addr, "literal", vec![b.into_val(env)]);
        assert_eq!(u32::from_val(env, &res), expected, "literal({b})");
    }

    for (b, e) in [(3u32, 21u64), (2, 1 << 32)] {
        assert_reverts(&runtime, "checked", &[b.into_val(env), e.into_val(env)]);
    }
}

/// A literal base is 256 bits if the exponent is not a literal.
#[test]
fn literal_base() {
    let runtime = build_solidity(
        r#"contract C {
            function is_zero(uint8 e) public pure returns (bool) {
                unchecked { return 2 ** e == 0; }
            }

            function below(uint32 v, uint8 decimals) public pure returns (bool) {
                return v < 10 ** decimals;
            }

            function assigned(uint8 decimals) public pure returns (uint64) {
                uint64 v = 10 ** decimals;
                return v;
            }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "is_zero", vec![8u32.into_val(env)]);
    assert!(!bool::from_val(env, &res), "is_zero(8)");

    for (v, decimals, expected) in [(7u32, 0u32, false), (7, 1, true), (u32::MAX, 10, true)] {
        let res =
            runtime.invoke_contract(addr, "below", vec![v.into_val(env), decimals.into_val(env)]);
        assert_eq!(
            bool::from_val(env, &res),
            expected,
            "below({v}, {decimals})"
        );
    }

    let res = runtime.invoke_contract(addr, "assigned", vec![19u32.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 10u64.pow(19));
    assert_reverts(&runtime, "assigned", &[20u32.into_val(env)]);
}

/// The base can be signed.
#[test]
fn signed_base() {
    let runtime = build_solidity(
        r#"contract C {
            function narrow(int8 b, uint32 e) public pure returns (int64) {
                return b ** e;
            }

            function narrow_wrapping(int8 b, uint32 e) public pure returns (int64) {
                unchecked { return b ** e; }
            }

            function wide(int64 b, uint8 e) public pure returns (int64) {
                return b ** e;
            }

            function literal(uint8 e) public pure returns (int64) {
                int256 v = (-2) ** e;
                return int64(v);
            }

            function constants() public pure returns (bool) {
                int256 a = 2 ** 3;
                int256 b = (-2) ** 3;
                return a == 8 && b == -8 && type(int64).min == -2 ** 63;
            }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    for (name, b, e, expected) in [
        ("narrow", -2i32, 7u32, -128i64),
        ("narrow", -5, 3, -125),
        ("narrow", -11, 2, 121),
        ("narrow", -1, 1001, -1),
        ("narrow", -128, 0, 1),
        ("narrow", -128, 1, -128),
        ("narrow_wrapping", 2, 7, -128),
        ("narrow_wrapping", -7, 3, -87), // -343 + 256
        ("narrow_wrapping", -2, 8, 0),
    ] {
        let res = runtime.invoke_contract(addr, name, vec![b.into_val(env), e.into_val(env)]);
        assert_eq!(i64::from_val(env, &res), expected, "{name}({b}, {e})");
    }
    for (b, e) in [(2i32, 7u32), (-2, 8), (-12, 2), (-6, 3), (-128, 2)] {
        assert_reverts(&runtime, "narrow", &[b.into_val(env), e.into_val(env)]);
    }

    for (b, e, expected) in [
        (-3i64, 3u32, -27i64),
        (-2, 63, i64::MIN),
        (-8, 21, i64::MIN),
        (7, 22, 3909821048582988049),
        (i64::MIN, 1, i64::MIN),
    ] {
        let res = runtime.invoke_contract(addr, "wide", vec![b.into_val(env), e.into_val(env)]);
        assert_eq!(i64::from_val(env, &res), expected, "wide({b}, {e})");
    }
    for (b, e) in [(2i64, 63u32), (-2, 64), (i64::MIN, 2)] {
        assert_reverts(&runtime, "wide", &[b.into_val(env), e.into_val(env)]);
    }

    for (e, expected) in [(0u32, 1i64), (5, -32), (62, 1 << 62), (63, i64::MIN)] {
        let res = runtime.invoke_contract(addr, "literal", vec![e.into_val(env)]);
        assert_eq!(i64::from_val(env, &res), expected, "literal({e})");
    }

    let res = runtime.invoke_contract(addr, "constants", vec![]);
    assert!(bool::from_val(env, &res));
}
