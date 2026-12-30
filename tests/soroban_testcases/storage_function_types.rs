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

fn assert_one_error(src: &str, message: &str, at: &str) {
    let ns = compile_soroban(src);
    let errors = errors(&ns);

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, message);
    // the error points at the state variable declaration
    assert_eq!(errors[0].loc.start(), src.find(at).unwrap());
}

// from sorobench: constructor/store_function_in_constructor.sol
#[test]
fn internal_function_state_variable() {
    assert_one_error(
        r#"contract C {
    function(uint64) internal returns (uint64) x;

    constructor() {
        x = double;
    }

    function double(uint64 v) internal pure returns (uint64) {
        return v * 2;
    }

    function use(uint64 v) public returns (uint64) {
        return x(v);
    }
}"#,
        "state variable 'x' has function type 'function(uint64) internal returns (uint64)', which cannot be stored on Soroban",
        "function(uint64) internal",
    );
}

// from sorobench: conversions/function_type_array_to_storage.sol
#[test]
fn external_function_array_state_variable() {
    assert_one_error(
        r#"contract C {
    function() external returns (uint64)[1] callbacks;

    function f() public returns (uint64) {
        return 1;
    }
}"#,
        "state variable 'callbacks' contains function type 'function() external returns (uint64)', which cannot be stored on Soroban",
        "function() external",
    );
}

// from sorobench: functionTypes/mapping_of_functions.sol
#[test]
fn mapping_to_function_state_variable() {
    assert_one_error(
        r#"contract C {
    mapping(uint64 => function() internal) stages;

    function f() public returns (uint64) {
        return 1;
    }
}"#,
        "state variable 'stages' contains function type 'function() internal', which cannot be stored on Soroban",
        "mapping(uint64",
    );
}

#[test]
fn struct_with_function_field_state_variable() {
    assert_one_error(
        r#"contract C {
    struct Hook {
        uint64 id;
        function() internal run;
    }

    Hook hook;

    function f() public returns (uint64) {
        return 1;
    }
}"#,
        "state variable 'hook' contains function type 'function() internal', which cannot be stored on Soroban",
        "Hook hook",
    );
}

// state variables without function types are unaffected
#[test]
fn state_without_function_types_accepted() {
    let ns = compile_soroban(
        r#"contract C {
    struct Item {
        uint64 id;
        address owner;
    }

    mapping(uint64 => Item) items;
    uint64[] ids;

    function add(uint64 id, address owner) public {
        items[id] = Item(id, owner);
        ids.push(id);
    }
}"#,
    );

    assert!(errors(&ns).is_empty(), "{:?}", errors(&ns));
}
