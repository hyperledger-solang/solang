// SPDX-License-Identifier: Apache-2.0
use crate::compile_soroban;
use solang_parser::diagnostics::Level;

#[test]
fn unsupported_evm_builtins_are_rejected_without_panic() {
    let cases = [
        "contract C { function f() public view returns (address) { return msg.sender; } }",
        "contract C { function f() public pure returns (bytes memory) { return msg.data; } }",
        "contract C { function f(bytes memory b) public pure returns (bytes20) { return ripemd160(b); } }",
    ];
    for src in cases {
        let ns = compile_soroban(src);
        assert!(
            ns.diagnostics
                .iter()
                .any(|d| d.level == Level::Error && d.message.contains("is not supported")),
            "expected clean unsupported error for: {src}\ngot: {:?}",
            ns.diagnostics
        );
    }
}
