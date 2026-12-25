// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, Symbol, Val, Vec as SorobanVec};

#[test]
fn checked_narrow_signed_division_min_by_neg_one_reverts() {
    let src = r#"
contract C {
    function div8(int8 a, int8 b) public pure returns (int8) {
        return a / b;
    }

    function div16(int16 a, int16 b) public pure returns (int16) {
        return a / b;
    }

    function div24(int24 a, int24 b) public pure returns (int24) {
        return a / b;
    }
}
"#;

    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    // Checked MIN / -1 must revert for narrow signed integer types.
    for (name, min_val) in [
        ("div8", -128i32),
        ("div16", -32768i32),
        ("div24", -(1i32 << 23)),
    ] {
        let mut args = SorobanVec::new(env);
        args.push_back(min_val.into_val(env));
        args.push_back((-1i32).into_val(env));
        let res =
            env.try_invoke_contract::<Val, soroban_sdk::Error>(addr, &Symbol::new(env, name), args);
        assert!(
            res.is_err(),
            "expected {name}({min_val}, -1) to revert on overflow, got {res:?}"
        );
    }

    // Normal signed divisions near the boundary still succeed.
    let ok1 = i32::from_val(
        env,
        &runtime.invoke_contract(
            addr,
            "div8",
            vec![(-128i32).into_val(env), 2i32.into_val(env)],
        ),
    );
    assert_eq!(ok1, -64);

    let ok2 = i32::from_val(
        env,
        &runtime.invoke_contract(
            addr,
            "div8",
            vec![(-127i32).into_val(env), (-1i32).into_val(env)],
        ),
    );
    assert_eq!(ok2, 127);
}
