// SPDX-License-Identifier: Apache-2.0

use solang::codegen::Options;
use solang::file_resolver::FileResolver;
use solang::sema::ast::Namespace;
use solang::{compile, Target};
use solang_parser::diagnostics::Level;
use std::ffi::OsStr;

fn compile_target(src: &str, target: Target) -> Namespace {
    let tmp_file = OsStr::new("test.sol");
    let mut cache = FileResolver::default();
    cache.set_file_contents(tmp_file.to_str().unwrap(), src.to_string());
    let opt = inkwell::OptimizationLevel::Default;

    let (_, ns) = compile(
        tmp_file,
        &mut cache,
        target,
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

fn compile_soroban(src: &str) -> Namespace {
    compile_target(src, Target::Soroban)
}

#[test]
fn arrays_and_multiple_returns_accepted() {
    let ns = compile_soroban(
        r#"contract test {
    struct Item {
        uint64 value;
    }

    function struct_array(Item[] memory data) public returns (uint64) {
        return uint64(data.length);
    }

    function struct_param(Item memory item) public returns (uint64) {
        return item.value;
    }

    function struct_return() public returns (Item memory) {
        return Item({ value: 1 });
    }

    function array_return() public returns (uint64[] memory) {
        uint64[] memory values = new uint64[](1);
        values[0] = 1;
        return values;
    }

    function multiple_returns() public returns (uint64, uint64) {
        return (1, 2);
    }
}"#,
    );

    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();

    assert!(!errors.iter().any(|diagnostic| diagnostic.message
        == "type 'uint64[] memory' is not supported as a Soroban external function return value"));
    assert!(!errors.iter().any(|diagnostic| diagnostic.message
        == "type 'struct test.Item[] memory' is not supported as a Soroban external function parameter"));

    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn struct_public_accessor_is_rejected() {
    let ns = compile_soroban(
        r#"contract test {
    struct Pair { uint64 first; uint64 second; }
    Pair public pair;
}"#,
    );

    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();

    assert_eq!(errors.len(), 1);
    assert!(errors.iter().any(|diagnostic| diagnostic.message
        == "type 'struct test.Pair' is not supported as a Soroban public variable accessor return value"));
}

#[test]
fn unsupported_event_parameters_are_rejected() {
    let ns = compile_soroban(
        r#"contract test {
    event Struct(Item indexed data);
    struct Item { uint64 value; }
    function go() public { emit Struct(Item({ value: 1 })); }
}"#,
    );

    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();

    assert_eq!(errors.len(), 1);
    assert!(errors.iter().any(|diagnostic| diagnostic.message
        == "type 'struct test.Item' is not supported as a Soroban event parameter"));
}

#[test]
fn exported_function_and_parameter_name_length_limits() {
    // 32-byte public function name, 30-byte parameter name, and >32-byte internal function are allowed.
    let ns = compile_soroban(
        r#"contract test {
    function exact_thirty_two_byte_func_name1(uint32 param_name_with_thirty_bytes_1) public pure returns (uint32) {
        return param_name_with_thirty_bytes_1;
    }

    function this_internal_function_name_is_definitely_longer_than_32_bytes() internal pure returns (uint32) {
        return 1;
    }
}"#,
    );

    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();
    assert!(errors.is_empty(), "{errors:?}");

    // >32-byte public function name should emit a diagnostic instead of panicking.
    let ns = compile_soroban(
        r#"contract test {
    function this_function_name_is_way_longer_than_32_chars() public pure returns (uint64) {
        return 42;
    }
}"#,
    );

    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors.iter().any(|diagnostic| {
        diagnostic
            .message
            .contains("exceeds maximum length of 32 bytes")
    }));

    // >32-byte mangled name from overloaded public functions should also emit a diagnostic.
    let ns = compile_soroban(
        r#"contract test {
    function f(uint256[][] memory a, uint256 b, uint256 c) public pure returns (uint256) {
        return uint256(a.length) + b + c;
    }

    function f(uint256 a) public pure returns (uint256) {
        return a;
    }
}"#,
    );

    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors.iter().any(|diagnostic| {
        diagnostic
            .message
            .contains("exceeds maximum length of 32 bytes")
    }));

    // >30-byte parameter name on a public function should emit a diagnostic instead of panicking.
    let ns = compile_soroban(
        r#"contract test {
    function ok_name(uint32 this_parameter_name_exceeds_30_bytes_limit) public pure returns (uint32) {
        return this_parameter_name_exceeds_30_bytes_limit;
    }
}"#,
    );

    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(errors.iter().any(|diagnostic| {
        diagnostic
            .message
            .contains("exceeds maximum length of 30 bytes")
    }));
}

#[test]
fn exported_names_ignore_overridden_base_parameters() {
    let ns = compile_soroban(
        r#"abstract contract Base {
    function f(uint32 this_parameter_name_exceeds_30_bytes_limit) public pure virtual returns (uint32) {
        return this_parameter_name_exceeds_30_bytes_limit;
    }
}
contract Derived is Base {
    function f(uint32 value) public pure override returns (uint32) {
        return value;
    }
}"#,
    );
    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();
    assert!(errors.is_empty(), "{errors:?}");
}
