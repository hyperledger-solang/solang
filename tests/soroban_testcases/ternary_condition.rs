// SPDX-License-Identifier: Apache-2.0

use solang::codegen::Options;
use solang::file_resolver::FileResolver;
use solang::sema::ast::Namespace;
use solang::{compile, Target};
use solang_parser::diagnostics::{Diagnostic, Level};
use std::ffi::OsStr;

fn compile_soroban(src: &str) -> Namespace {
    let tmp_file = OsStr::new("test.sol");
    let mut cache = FileResolver::default();
    cache.set_file_contents(tmp_file.to_str().unwrap(), src.to_string());
    let opt = inkwell::OptimizationLevel::Default;

    let (_, ns) = compile(
        tmp_file,
        &mut cache,
        Target::Soroban,
        &Options {
            opt_level: opt.into(),
            log_runtime_errors: true,
            log_prints: true,
            #[cfg(feature = "wasm_opt")]
            wasm_opt: Some(contract_build::OptimizationPasses::Z),
            soroban_version: None,
            ..Default::default()
        },
        std::vec!["unknown".to_string()],
        "0.0.1",
    );

    ns
}

fn errors(ns: &Namespace) -> Vec<&Diagnostic> {
    ns.diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect()
}

/// Compile `src`, expect exactly one error with `message`, located at `cond` in the source
fn assert_one_error_at(src: &str, message: &str, cond: &str) {
    let ns = compile_soroban(src);
    let errors = errors(&ns);

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, message);
    assert_eq!(errors[0].loc.start(), src.find(cond).unwrap());
}

// https://github.com/hyperledger-solang/solang/issues/2012
#[test]
fn non_bool_variable_condition_in_return() {
    assert_one_error_at(
        r#"contract Test {
    function f(uint32 a, uint32 b) public returns (uint32) {
        return a ? b : a;
    }
}"#,
        "conversion from uint32 to bool not possible",
        "a ? b",
    );
}

// https://github.com/hyperledger-solang/solang/issues/2011
#[test]
fn rational_literal_condition_in_return() {
    assert_one_error_at(
        r#"contract Test {
    function sub(uint32 a, uint32 b) public returns (uint32) {
        return 0.4294967 ? b : a;
    }
}"#,
        "conversion from rational to bool not possible",
        "0.4294967",
    );
}

// https://github.com/hyperledger-solang/solang/issues/2015
#[test]
fn void_call_condition_in_return() {
    assert_one_error_at(
        r#"contract Test {
    function nothing() public {
    }

    function f(uint32 a, uint32 b) public returns (uint32) {
        return nothing() ? b : a;
    }
}"#,
        "function or method does not return a value",
        "nothing() ?",
    );

    assert_one_error_at(
        r#"contract Test {
    function f(uint32 a, uint32 b) public returns (uint32) {
        return print("increment") ? b : a;
    }
}"#,
        "function or method does not return a value",
        "print(",
    );
}

#[test]
fn non_bool_condition_in_destructure() {
    assert_one_error_at(
        r#"contract Test {
    function f(uint64 x) public pure returns (uint64, uint64) {
        (uint64 a, uint64 b) = x ? (1, 2) : (3, 4);
        return (a, b);
    }
}"#,
        "conversion from uint64 to bool not possible",
        "x ?",
    );
}

#[test]
fn bool_conditions_compile() {
    let ns = compile_soroban(
        r#"contract Test {
    function f(uint32 a, uint32 b, bool c) public pure returns (uint32) {
        return c ? b : a;
    }

    function g(uint32 a, uint32 b) public pure returns (uint32) {
        return a > b ? a : b;
    }

    function h(bool c) public pure returns (uint64, uint64) {
        (uint64 x, uint64 y) = c ? (1, 2) : (3, 4);
        return (x, y);
    }
}"#,
    );

    assert!(errors(&ns).is_empty(), "{:?}", errors(&ns));
}
