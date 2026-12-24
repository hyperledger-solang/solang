// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, compile_soroban};
use solang_parser::diagnostics::Level;

// https://github.com/hyperledger-solang/solang/issues/2006
#[test]
fn overly_long_contract_name_is_rejected() {
    for length in [201, 250, 300] {
        let ns = compile_soroban(&format!("contract {} {{}}", "a".repeat(length)));

        let expected = format!("contract name is {length} bytes long, the maximum is 200");

        assert!(ns
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.level == Level::Error && diagnostic.message == expected));
    }
}

#[test]
fn longest_contract_name_links() {
    let src = format!(
        "contract {} {{ function f() public returns (uint64) {{ return 1; }} }}",
        "a".repeat(200)
    );

    let runtime = build_solidity(&src, |_| {});

    assert!(!runtime.contracts.is_empty());
}
