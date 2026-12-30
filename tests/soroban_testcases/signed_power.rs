// SPDX-License-Identifier: Apache-2.0
use crate::{build_solidity, compile_soroban};
use solang_parser::diagnostics::Level;
use soroban_sdk::{FromVal, IntoVal, Symbol, Val, I256, U256};

fn err(e: &soroban_sdk::Env, a: &soroban_sdk::Address, f: &str, args: soroban_sdk::Vec<Val>) {
    assert!(
        e.try_invoke_contract::<Val, Val>(a, &Symbol::new(e, f), args)
            .is_err(),
        "{f} should revert"
    );
}

#[test]
fn signed_power_const_and_literal_base() {
    let src = r#"contract C {
            function const_neg() public pure returns (int256) { return (-2) ** 3; }
            function bounds() public pure returns (bool) {
                require(type(int8).min == -2**7 && type(int16).min == -2**15);
                require(type(int128).min == -2**127 && type(int256).min == -2**255);
                int256 x = -2**255;
                unchecked { require(-x == x); }
                require((-2)**255 == type(int256).min);
                require((-5)**109 == -15407439555097886824447823540679418548304813185723105561919510364532470703125);
                require((-256)**31 == -452312848583266388373324160190187140051835877600158453279131187530910662656);
                unchecked {
                    require(-2**113 == -10384593717069655257060992658440192);
                    require(-2**114 == 20769187434139310514121985316880384);
                    require(unch(1113) == 0);
                }
                return true;
            }
            function unch(uint256 x) public pure returns (int256) { unchecked { return -2 ** x; } }
            function c2(uint256 y) public pure returns (int256) { return (-2) ** y; }
            function c5(uint256 y) public pure returns (int256) { return (-5) ** y; }
            function c256(uint256 y) public pure returns (int256) { return (-256) ** y; }
            function cmin(uint256 y) public pure returns (int256) { return ((-2) ** 255) ** y; }
        }"#;
    let ns = compile_soroban(src);
    let errs: Vec<_> = ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .collect();
    assert!(errs.is_empty(), "DIAGNOSTICS: {errs:#?}");
    let rt = build_solidity(src, |_| {});
    let (a, e) = (rt.contracts.last().unwrap(), &rt.env);
    assert_eq!(
        I256::from_val(e, &rt.invoke_contract(a, "const_neg", vec![])),
        I256::from_i128(e, -8)
    );
    assert!(bool::from_val(e, &rt.invoke_contract(a, "bounds", vec![])));
    for (x, w) in [(0u128, 1i128), (1, -2), (2, 4), (13, -8192)] {
        let r = rt.invoke_contract(a, "unch", vec![U256::from_u128(e, x).into_val(e)]);
        assert_eq!(I256::from_val(e, &r), I256::from_i128(e, w));
    }
    for (f, y) in [("c2", 256u128), ("c5", 110), ("c256", 32), ("cmin", 2)] {
        err(
            e,
            a,
            f,
            soroban_sdk::vec![e, U256::from_u128(e, y).into_val(e)],
        );
    }
}

#[test]
fn signed_power_narrow_and_wide_overflow() {
    let rt = build_solidity(
        r#"contract C {
            function f(int8 x, uint256 y) public pure returns (int256) { return x ** y; }
            function g(int256 x, uint256 y) public pure returns (int256) { return x ** y; }
            function wide() public pure returns (bool) {
                int256 a = -7;
                int256 b = -63;
                require(a**90 == 11450477594321044359340126713545146077054004823284978858214566372120240027249);
                require(b**42 == 3735107253208426854890677539053540390278853997836851167913009474475553834369);
                return true;
            }
        }"#,
        |_| {},
    );
    let (a, e) = (rt.contracts.last().unwrap(), &rt.env);
    assert!(bool::from_val(e, &rt.invoke_contract(a, "wide", vec![])));
    for (x, y, w) in [
        (2i32, 6u128, 64i128),
        (-2, 6, 64),
        (-2, 7, -128),
        (7, 2, 49),
        (-7, 2, 49),
        (-128, 0, 1),
        (-128, 1, -128),
        (-11, 2, 121),
        (-5, 3, -125),
    ] {
        let r = rt.invoke_contract(
            a,
            "f",
            vec![x.into_val(e), U256::from_u128(e, y).into_val(e)],
        );
        assert_eq!(I256::from_val(e, &r), I256::from_i128(e, w), "f({x},{y})");
    }
    for (x, y) in [
        (2i32, 7u128),
        (-2, 8),
        (6, 3),
        (-7, 3),
        (-128, 31),
        (-128, 256),
        (-12, 2),
        (-6, 3),
    ] {
        err(
            e,
            a,
            "f",
            soroban_sdk::vec![e, x.into_val(e), U256::from_u128(e, y).into_val(e)],
        );
    }
    for (x, y) in [(-7i128, 91u128), (-63, 43)] {
        err(
            e,
            a,
            "g",
            soroban_sdk::vec![
                e,
                I256::from_i128(e, x).into_val(e),
                U256::from_u128(e, y).into_val(e)
            ],
        );
    }
}

#[test]
fn signed_exponent_still_rejected() {
    let ns = compile_soroban("contract C { function f(int256 x, int256 y) public pure returns (int256) { return x ** y; } }");
    assert!(ns.diagnostics.iter().any(|d| d.level == Level::Error));
}
