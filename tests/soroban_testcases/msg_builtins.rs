// SPDX-License-Identifier: Apache-2.0

use solang::codegen::Options;
use solang::file_resolver::FileResolver;
use solang::sema::ast::Namespace;
use solang::{compile, Target};
use solang_parser::diagnostics::Level;
use std::ffi::OsStr;

fn compile_soroban(src: &str) -> Namespace {
    let tmp_file = OsStr::new("test.sol");
    let mut cache = FileResolver::default();
    cache.set_file_contents(tmp_file.to_str().unwrap(), src.to_string());

    let (_, ns) = compile(
        tmp_file,
        &mut cache,
        Target::Soroban,
        &Options {
            opt_level: inkwell::OptimizationLevel::Default.into(),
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

fn errors(ns: &Namespace) -> Vec<String> {
    ns.diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .map(|diagnostic| diagnostic.message.clone())
        .collect()
}

#[test]
fn msg_sender_is_rejected() {
    let ns = compile_soroban(
        r#"contract C {
    function f() public view returns (address) {
        return msg.sender;
    }
}"#,
    );

    assert_eq!(
        errors(&ns),
        vec!["'msg.sender' is not available on Soroban. Use requireAuth() on the address that must authorize the call. See https://solang.readthedocs.io/en/latest/targets/soroban_language_compatibility.html#authorization-model"]
    );
}

#[test]
fn msg_data_is_rejected() {
    let ns = compile_soroban(
        r#"contract D {
    bytes data;
    function f() public { data = msg.data; }
}"#,
    );

    assert_eq!(errors(&ns), vec!["'msg.data' is not available on Soroban"]);
}
