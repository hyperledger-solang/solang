// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{vec, Error, IntoVal, Symbol};

/// Regression test for #2130: division/modulo by zero must revert even when
/// the result is only compared. Without an explicit zero guard, LLVM treats
/// the raw div/rem as undefined behaviour and folds the comparison away.
#[test]
fn division_and_modulo_by_zero_revert_even_when_only_compared() {
    let runtime = build_solidity(
        r#"contract C {
            function udiv_cmp(uint64 a, uint64 b) public pure returns (bool) {
                return a / b != 123;
            }
            function udiv(uint64 a, uint64 b) public pure returns (uint64) {
                return a / b;
            }
            function sdiv_cmp(int64 a, int64 b) public pure returns (bool) {
                return a / b != 123;
            }
            function sdiv(int64 a, int64 b) public pure returns (int64) {
                return a / b;
            }
            function umod_cmp(uint64 a, uint64 b) public pure returns (bool) {
                return a % b <= a;
            }
            function umod(uint64 a, uint64 b) public pure returns (uint64) {
                return a % b;
            }
            function smod_cmp(int64 a, int64 b) public pure returns (bool) {
                return a % b != 123;
            }
            function smod(int64 a, int64 b) public pure returns (int64) {
                return a % b;
            }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    // Comparison-only results with a zero divisor must revert, not fold away.
    for name in ["udiv_cmp", "umod_cmp"] {
        let res = env.try_invoke_contract::<bool, Error>(
            addr,
            &Symbol::new(env, name),
            vec![env, 7_u64.into_val(env), 0_u64.into_val(env)],
        );
        assert!(res.is_err(), "{name} by zero should revert");
    }
    for name in ["sdiv_cmp", "smod_cmp"] {
        let res = env.try_invoke_contract::<bool, Error>(
            addr,
            &Symbol::new(env, name),
            vec![env, 7_i64.into_val(env), 0_i64.into_val(env)],
        );
        assert!(res.is_err(), "{name} by zero should revert");
    }

    // Direct returns with a zero divisor must revert too.
    for name in ["udiv", "umod"] {
        let res = env.try_invoke_contract::<u64, Error>(
            addr,
            &Symbol::new(env, name),
            vec![env, 7_u64.into_val(env), 0_u64.into_val(env)],
        );
        assert!(res.is_err(), "{name} by zero should revert");
    }
    for name in ["sdiv", "smod"] {
        let res = env.try_invoke_contract::<i64, Error>(
            addr,
            &Symbol::new(env, name),
            vec![env, 7_i64.into_val(env), 0_i64.into_val(env)],
        );
        assert!(res.is_err(), "{name} by zero should revert");
    }

    // Non-zero divisors still compute correctly.
    let res = env.try_invoke_contract::<bool, Error>(
        addr,
        &Symbol::new(env, "udiv_cmp"),
        vec![env, 7_u64.into_val(env), 2_u64.into_val(env)],
    );
    assert_eq!(res, Ok(Ok(true)));

    let res = env.try_invoke_contract::<u64, Error>(
        addr,
        &Symbol::new(env, "udiv"),
        vec![env, 7_u64.into_val(env), 2_u64.into_val(env)],
    );
    assert_eq!(res, Ok(Ok(3)));

    let res = env.try_invoke_contract::<bool, Error>(
        addr,
        &Symbol::new(env, "sdiv_cmp"),
        vec![env, (-7_i64).into_val(env), 2_i64.into_val(env)],
    );
    assert_eq!(res, Ok(Ok(true)));

    let res = env.try_invoke_contract::<i64, Error>(
        addr,
        &Symbol::new(env, "sdiv"),
        vec![env, (-7_i64).into_val(env), 2_i64.into_val(env)],
    );
    assert_eq!(res, Ok(Ok(-3)));

    let res = env.try_invoke_contract::<bool, Error>(
        addr,
        &Symbol::new(env, "umod_cmp"),
        vec![env, 7_u64.into_val(env), 2_u64.into_val(env)],
    );
    assert_eq!(res, Ok(Ok(true)));

    let res = env.try_invoke_contract::<u64, Error>(
        addr,
        &Symbol::new(env, "umod"),
        vec![env, 7_u64.into_val(env), 2_u64.into_val(env)],
    );
    assert_eq!(res, Ok(Ok(1)));

    let res = env.try_invoke_contract::<bool, Error>(
        addr,
        &Symbol::new(env, "smod_cmp"),
        vec![env, (-7_i64).into_val(env), 2_i64.into_val(env)],
    );
    assert_eq!(res, Ok(Ok(true)));

    let res = env.try_invoke_contract::<i64, Error>(
        addr,
        &Symbol::new(env, "smod"),
        vec![env, (-7_i64).into_val(env), 2_i64.into_val(env)],
    );
    assert_eq!(res, Ok(Ok(-1)));
}
