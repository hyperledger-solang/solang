// SPDX-License-Identifier: Apache-2.0

use crate::compile_soroban;
use solang::sema::ast::Namespace;
use solang_parser::diagnostics::{Diagnostic, Level};

// Soroban calls functions by name and has no 4-byte selectors, so the selector-based
// features are rejected. https://github.com/hyperledger-solang/solang/issues/2168

const SELECTOR_ERROR: &str = "function selectors are not available on Soroban, because Soroban calls functions by name, not by selector";

fn errors(ns: &Namespace) -> Vec<&Diagnostic> {
    ns.diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect()
}

fn assert_one_error_at(src: &str, message: &str, at: &str) {
    let ns = compile_soroban(src);
    let errors = errors(&ns);

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, message);
    assert_eq!(errors[0].loc.start(), src.find(at).unwrap());
}

#[test]
fn abi_encode_with_selector_rejected() {
    // used to crash: type 'function_selector' is not supported by the Soroban encoder
    assert_one_error_at(
        r#"contract C {
    function f(uint64 x) public pure returns (bytes memory) {
        return abi.encodeWithSelector(bytes4(0x12345678), x);
    }
}"#,
        "'abi.encodeWithSelector' is not available on Soroban, because Soroban calls functions by name, not by selector. Use 'abi.encodeCall' or 'abi.encode(\"name\", args...)'",
        "abi.encodeWithSelector",
    );
}

#[test]
fn abi_encode_with_signature_rejected() {
    assert_one_error_at(
        r#"contract C {
    function a(address t, address to) public {
        t.call(abi.encodeWithSignature("transfer(address,int128)", to, int128(5)));
    }
}"#,
        "'abi.encodeWithSignature' is not available on Soroban, because Soroban calls functions by name, not by selector. Use 'abi.encodeCall' or 'abi.encode(\"name\", args...)'",
        "abi.encodeWithSignature",
    );
}

#[test]
fn msg_sig_rejected() {
    assert_one_error_at(
        r#"contract C {
    function sig() public pure returns (bytes4) {
        return msg.sig;
    }
}"#,
        "'msg.sig' is not available on Soroban, because Soroban calls functions by name, not by selector",
        "msg.sig",
    );
}

#[test]
fn function_selector_rejected() {
    // external function of an interface
    assert_one_error_at(
        r#"interface IToken {
    function transfer(address to, int128 amount) external;
}

contract C {
    function sel() public pure returns (bytes4) {
        return IToken.transfer.selector;
    }
}"#,
        SELECTOR_ERROR,
        "IToken.transfer.selector",
    );

    // own external function
    assert_one_error_at(
        r#"contract C {
    function own() public view returns (bytes4) {
        return this.own.selector;
    }
}"#,
        SELECTOR_ERROR,
        "this.own.selector",
    );

    // function of the contract itself
    assert_one_error_at(
        r#"contract C {
    function g() public pure returns (uint64) {
        return 1;
    }

    function sel() public pure returns (bytes4) {
        return C.g.selector;
    }
}"#,
        SELECTOR_ERROR,
        "C.g.selector",
    );
}

#[test]
fn event_selector_rejected() {
    assert_one_error_at(
        r#"contract C {
    event E(uint256 x);

    function f() public pure returns (bytes32) {
        return E.selector;
    }
}"#,
        "event selector is not supported on Soroban",
        "E.selector",
    );

    assert_one_error_at(
        r#"event E();

contract C {
    function f() public pure returns (bytes32) {
        return E.selector;
    }
}"#,
        "event selector is not supported on Soroban",
        "E.selector",
    );
}

#[test]
fn call_payload_by_name_still_compiles() {
    let ns = compile_soroban(
        r#"contract C {
    function a(address t, address to) public {
        t.call(abi.encode("transfer", to, int128(5)));
    }
}"#,
    );

    assert!(errors(&ns).is_empty(), "{:?}", errors(&ns));
}
