// SPDX-License-Identifier: Apache-2.0

use crate::compile_soroban;
use solang::sema::ast::Namespace;
use solang_parser::diagnostics::{Diagnostic, Level};

const NEW_ERROR: &str = "creating a contract with 'new' is not supported on Soroban. Upload the Wasm of the contract and use 'deployContract(wasm_hash, salt, args...)'";

fn errors(ns: &Namespace) -> Vec<&Diagnostic> {
    ns.diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect()
}

fn assert_new_rejected(src: &str, at: &str) {
    let ns = compile_soroban(src);
    let errors = errors(&ns);

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, NEW_ERROR);
    assert_eq!(errors[0].loc.start(), src.find(at).unwrap());
}

#[test]
fn new_contract_rejected() {
    // used to crash: type 'function_selector' is not supported by the Soroban encoder
    assert_new_rejected(
        r#"contract D {}

contract C {
    function f() public {
        new D();
    }
}"#,
        "new D()",
    );
}

#[test]
fn new_contract_with_arguments_rejected() {
    assert_new_rejected(
        r#"contract D {
    uint64 x;

    constructor(uint64 a) {
        x = a;
    }
}

contract C {
    function f() public returns (address) {
        D d = new D(1);
        return address(d);
    }
}"#,
        "new D(1)",
    );

    // named arguments
    assert_new_rejected(
        r#"contract D {
    uint64 x;

    constructor(uint64 a) {
        x = a;
    }
}

contract C {
    function f() public returns (address) {
        D d = new D({a: 1});
        return address(d);
    }
}"#,
        "new D({a: 1})",
    );
}

#[test]
fn new_contract_with_call_options_rejected() {
    assert_new_rejected(
        r#"contract D {}

contract C {
    function f(bytes32 s) public {
        new D{salt: s}();
    }
}"#,
        "new D{salt: s}()",
    );

    assert_new_rejected(
        r#"contract D {}

contract C {
    function f(bytes32 s) public {
        D d = (new D){salt: s}();
    }
}"#,
        "(new D){salt: s}()",
    );
}

#[test]
fn new_contract_in_state_variable_rejected() {
    assert_new_rejected(
        r#"contract D {}

contract C {
    D d = new D();
}"#,
        "new D()",
    );
}

#[test]
fn new_array_and_deploy_contract_still_compile() {
    let ns = compile_soroban(
        r#"contract C {
    function deploy(bytes32 wasm_hash, bytes32 salt) public returns (address) {
        return deployContract(wasm_hash, salt);
    }

    function lengths() public pure returns (uint64) {
        uint64[] memory a = new uint64[](3);
        bytes memory b = new bytes(4);
        return uint64(a.length) + uint64(b.length);
    }
}"#,
    );

    assert!(errors(&ns).is_empty(), "{:?}", errors(&ns));
}
