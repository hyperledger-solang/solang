// SPDX-License-Identifier: Apache-2.0

use crate::compile_soroban;
use solang_parser::diagnostics::Level;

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

// Soroban event-field validation was removed (see the TODO in
// src/codegen/targets/soroban/mod.rs `validate_contract`): the old gate enforced
// EVM-derived rules (e.g. reject indexed structs) that don't match Soroban, and the
// real restrictions are still being researched. Until that's resolved, event fields
// — including an indexed struct — are no longer rejected at compile time.
// TODO: re-add event validation once the correct Soroban topic/data rules are
// settled (events-spec.md §4 P5/P7/P8).
#[test]
fn external_function_parameter_is_rejected() {
    let ns = compile_soroban("contract C { function f(function() external g) public {} }");
    let errors = ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .collect::<Vec<_>>();
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "type 'function() external' is not supported as a Soroban external function parameter"
    );
}

#[test]
fn external_function_return_is_rejected() {
    let ns = compile_soroban("contract C { function h() external {} function f() public view returns (function() external) { return this.h; } }");
    let errors = ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .collect::<Vec<_>>();
    assert_eq!(errors.len(), 1);
    assert_eq!(
        errors[0].message,
        "type 'function() external' is not supported as a Soroban external function return value"
    );
}

#[test]
fn event_parameters_are_not_validated() {
    let ns = compile_soroban(
        r#"contract test {
    event Struct(Item indexed data);
    struct Item { uint64 value; }
    function go() public { emit Struct(Item({ value: 1 })); }
}"#,
    );

    assert!(
        !ns.diagnostics
            .iter()
            .any(|d| d.level == Level::Error && d.message.contains("Soroban event parameter")),
        "event field validation was removed; no event-parameter rejection expected"
    );
}

#[test]
fn event_name_over_32_chars_is_rejected() {
    // The event name is 33 characters.
    let ns = compile_soroban(
        r#"contract test {
    event EventNameThatIsExactly33CharsLong(uint64 value);
    function go() public { emit EventNameThatIsExactly33CharsLong(1); }
}"#,
    );

    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();

    assert!(
        errors.iter().any(|diagnostic| diagnostic
            .message
            .contains("Soroban event name 'EventNameThatIsExactly33CharsLong' is 33 bytes")),
        "{errors:?}"
    );
}

#[test]
fn event_field_name_over_30_chars_is_rejected() {
    let ns = compile_soroban(
        r#"contract test {
    event E(uint64 fieldNameExceedingThirtyChars01);
    function go() public { emit E(1); }
}"#,
    );

    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();

    assert!(
        errors.iter().any(|diagnostic| diagnostic
            .message
            .contains("Soroban event field name 'fieldNameExceedingThirtyChars01' is 31 bytes")),
        "{errors:?}"
    );
}

#[test]
fn extend_ttl_on_instance_storage_is_rejected() {
    let ns = compile_soroban(
        r#"contract C {
            uint64 instance x = 1;
            function f() public view returns (int64) {
                return x.extendTtl(100, 200);
            }
        }"#,
    );
    let errors: Vec<_> = ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .collect();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].message,
        "Calling extendTtl() on instance storage is not allowed. Use `extendInstanceTtl()` instead."
    );
}

#[test]
fn extend_ttl_on_non_state_variable_is_rejected() {
    let cases = [
        r#"contract C {
            mapping(uint64 => uint64) persistent m;
            function f(uint64 k) public view returns (int64) {
                return m[k].extendTtl(100, 200);
            }
        }"#,
        r#"contract C {
            struct S { uint64 x; }
            S persistent s;
            function f() public view returns (int64) {
                return s.x.extendTtl(100, 200);
            }
        }"#,
    ];

    for src in cases {
        let ns = compile_soroban(src);
        let errors: Vec<_> = ns
            .diagnostics
            .iter()
            .filter(|d| d.level == Level::Error)
            .collect();
        assert_eq!(errors.len(), 1, "src: {src}, errors: {errors:?}");
        assert_eq!(
            errors[0].message,
            "extendTtl() is only supported on top-level state variables"
        );
    }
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
