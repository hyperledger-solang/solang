// SPDX-License-Identifier: Apache-2.0

use crate::compile_soroban;
use solang_parser::diagnostics::Level;

#[test]
fn fixed_bytes_index_assignment_is_rejected() {
    let ns = compile_soroban(
        r#"contract T {
    function bad(bytes4 b) public pure returns (bytes4) {
        b[0] = 0x01;
        return b;
    }
}"#,
    );

    let errors = ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .collect::<Vec<_>>();

    assert!(
        !errors.is_empty(),
        "assigning to bytesN[i] must be a sema error"
    );
}

#[test]
fn bytesn_array_abi_is_supported() {
    let ns = compile_soroban(
        r#"contract T {
    function f(bytes32[] memory data) public pure returns (uint64) {
        return uint64(data.length);
    }
}"#,
    );

    let errors = ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .collect::<Vec<_>>();

    assert!(
        errors.is_empty(),
        "bytes32[] memory param must be accepted, got: {errors:?}"
    );
}

#[test]
fn bytes_array_abi_is_supported() {
    let ns = compile_soroban(
        r#"contract T {
    function f(bytes[] memory data) public pure returns (uint64) {
        return uint64(data.length);
    }
}"#,
    );

    let errors = ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .collect::<Vec<_>>();

    assert!(
        errors.is_empty(),
        "bytes[] memory param must be accepted, got: {errors:?}"
    );
}
