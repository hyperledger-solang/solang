// SPDX-License-Identifier: Apache-2.0

use crate::compile_soroban;
use solang_parser::diagnostics::Level;

#[test]
fn try_catch_is_rejected_on_soroban() {
    let src = r#"
contract C {
    function f(address other) public {
        try I(other).g() {} catch {}
    }
}

interface I {
    function g() external;
}
"#;

    let ns = compile_soroban(src);

    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors[0]
        .message
        .starts_with("The try-catch statement is not supported on Soroban"));
}
