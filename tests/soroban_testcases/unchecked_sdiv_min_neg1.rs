// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

#[test]
fn unchecked_signed_division_min_by_neg_one_wraps() {
    let src = r#"
contract C {
    function udiv32(int32 a, int32 b) public pure returns (int32) {
        unchecked {
            return a / b;
        }
    }

    function udiv64(int64 a, int64 b) public pure returns (int64) {
        unchecked {
            return a / b;
        }
    }
}
"#;

    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let r32 = i32::from_val(
        env,
        &runtime.invoke_contract(
            addr,
            "udiv32",
            vec![i32::MIN.into_val(env), (-1i32).into_val(env)],
        ),
    );
    assert_eq!(r32, i32::MIN);

    let r64 = i64::from_val(
        env,
        &runtime.invoke_contract(
            addr,
            "udiv64",
            vec![i64::MIN.into_val(env), (-1i64).into_val(env)],
        ),
    );
    assert_eq!(r64, i64::MIN);

    let ok32 = i32::from_val(
        env,
        &runtime.invoke_contract(
            addr,
            "udiv32",
            vec![i32::MIN.into_val(env), 2i32.into_val(env)],
        ),
    );
    assert_eq!(ok32, i32::MIN / 2);

    let ok64 = i64::from_val(
        env,
        &runtime.invoke_contract(
            addr,
            "udiv64",
            vec![(-10i64).into_val(env), 2i64.into_val(env)],
        ),
    );
    assert_eq!(ok64, -5);
}
