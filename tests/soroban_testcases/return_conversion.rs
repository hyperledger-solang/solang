// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

// `return T.unwrap(x)` into a wider return type was not converted in sema, so codegen
// emitted a same-size cast and LLVM aborted (on every target). The value is now widened
// like any other returned value.

#[test]
fn unwrap_widened_on_return() {
    let runtime = build_solidity(
        r#"type Amount is uint64;
        type Delta is int32;
        contract C {
            function amount(Amount a) public pure returns (uint128) {
                return Amount.unwrap(a);
            }
            function delta(Delta d) public pure returns (int128) {
                return Delta.unwrap(d);
            }
            function pick(Amount a, bool b) public pure returns (uint128) {
                return b ? Amount.unwrap(a) : 7;
            }
            function same(Amount a) public pure returns (uint64) {
                return Amount.unwrap(a);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "amount", vec![u64::MAX.into_val(env)]);
    assert_eq!(u128::from_val(env, &res), u64::MAX as u128);

    // a negative value is sign extended
    let res = runtime.invoke_contract(addr, "delta", vec![(-5_i32).into_val(env)]);
    assert_eq!(i128::from_val(env, &res), -5);

    let res = runtime.invoke_contract(addr, "pick", vec![9_u64.into_val(env), true.into_val(env)]);
    assert_eq!(u128::from_val(env, &res), 9);

    let res = runtime.invoke_contract(addr, "pick", vec![9_u64.into_val(env), false.into_val(env)]);
    assert_eq!(u128::from_val(env, &res), 7);

    let res = runtime.invoke_contract(addr, "same", vec![3_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 3);
}

#[test]
fn unwrap_narrowing_on_return_is_an_error() {
    let ns = crate::compile_soroban(
        r#"type Amount is uint64;
        contract C {
            function f(Amount a) public pure returns (uint32) {
                return Amount.unwrap(a);
            }
        }"#,
    );

    let errors = ns.diagnostics.errors();
    assert_eq!(errors.len(), 1);
    assert!(
        errors[0]
            .message
            .contains("implicit conversion would truncate"),
        "{}",
        errors[0].message
    );
}
