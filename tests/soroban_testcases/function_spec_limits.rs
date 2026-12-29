// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, compile_soroban};
use solang_parser::diagnostics::Level;
use soroban_sdk::{IntoVal, Val};

#[test]
fn function_name_over_32_bytes_is_rejected() {
    let ns = compile_soroban(
        r#"contract C {
    function testCheckedOperatorInUncheckedBlock() public pure returns (uint64) {
        return 1;
    }
}"#,
    );

    let errors: Vec<_> = ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .collect();

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].message,
        "Soroban function name 'testCheckedOperatorInUncheckedBlock' is 35 bytes, which exceeds the 32-byte limit"
    );
}

#[test]
fn overloaded_mangled_function_name_over_32_bytes_is_rejected() {
    let ns = compile_soroban(
        r#"contract C {
    function test(uint256[2][] calldata a, uint256 i, uint256 j) public pure returns (uint256) {
        return a[i][j];
    }

    function test(uint256 a) public pure returns (uint256) {
        return a;
    }
}"#,
    );

    let errors: Vec<_> = ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .collect();

    let expected = "Soroban function name 'test_uint256Array2Array_uint256_uint256' is 39 bytes, which exceeds the 32-byte limit";
    assert!(errors.iter().any(|d| d.message == expected), "{errors:?}");
}

#[test]
fn parameter_name_over_30_bytes_is_rejected() {
    let ns = compile_soroban(
        r#"contract C {
    function f(uint64 paramNameExceedingThirtyChars01) public pure returns (uint64) {
        return paramNameExceedingThirtyChars01;
    }
}"#,
    );

    let errors: Vec<_> = ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .collect();

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].message,
        "Soroban function parameter name 'paramNameExceedingThirtyChars01' is 31 bytes, which exceeds the 30-byte limit"
    );
}

#[test]
fn function_with_more_than_10_parameters_is_rejected() {
    let ns = compile_soroban(
        r#"contract C {
    function f(
        uint64 a1, uint64 a2, uint64 a3, uint64 a4, uint64 a5,
        uint64 a6, uint64 a7, uint64 a8, uint64 a9, uint64 a10,
        uint64 a11
    ) public pure returns (uint64) {
        return a1 + a11;
    }
}"#,
    );

    let errors: Vec<_> = ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .collect();

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].message,
        "Soroban function 'f' has 11 parameters, which exceeds the limit of 10"
    );
}

#[test]
fn constructor_with_more_than_10_parameters_is_rejected() {
    let ns = compile_soroban(
        r#"contract C {
    uint64 persistent total;
    constructor(
        uint64 a1, uint64 a2, uint64 a3, uint64 a4, uint64 a5,
        uint64 a6, uint64 a7, uint64 a8, uint64 a9, uint64 a10,
        uint64 a11
    ) {
        total = a1 + a11;
    }
}"#,
    );

    let errors: Vec<_> = ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .collect();

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].message,
        "Soroban function '__constructor' has 11 parameters, which exceeds the limit of 10"
    );
}

#[test]
fn exact_spec_limits_and_internal_long_names_compile_and_run() {
    let src = r#"contract C {
    function internalHelperFunctionNameExceedingThirtyTwoBytes(
        uint64 veryLongInternalParameterNameExceedingThirtyBytes,
        uint64 a2, uint64 a3, uint64 a4, uint64 a5,
        uint64 a6, uint64 a7, uint64 a8, uint64 a9, uint64 a10,
        uint64 a11
    ) internal pure returns (uint64) {
        return veryLongInternalParameterNameExceedingThirtyBytes
            + a2 + a3 + a4 + a5 + a6 + a7 + a8 + a9 + a10 + a11;
    }

    function exactlyThirtyTwoByteFunctionName(
        uint64 paramNameOfExactlyThirtyBytes0,
        uint64 a2, uint64 a3, uint64 a4, uint64 a5,
        uint64 a6, uint64 a7, uint64 a8, uint64 a9, uint64 a10
    ) public pure returns (uint64) {
        return internalHelperFunctionNameExceedingThirtyTwoBytes(
            paramNameOfExactlyThirtyBytes0,
            a2, a3, a4, a5, a6, a7, a8, a9, a10, 1
        );
    }
}"#;

    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let args: Vec<Val> = (1_u64..=10_u64).map(|n| n.into_val(env)).collect();
    let res = runtime.invoke_contract(addr, "exactlyThirtyTwoByteFunctionName", args);
    let expected: Val = 56_u64.into_val(env);
    assert!(expected.shallow_eq(&res));
}
