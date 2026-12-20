// SPDX-License-Identifier: Apache-2.0

use crate::compile_soroban;
use solang_parser::diagnostics::Level;

#[test]
fn recursive_struct_via_array() {
    let src = r#"contract C {
    struct S {
        S[] x;
    }

    function f() public pure returns (uint256) {
        return 1;
    }
}"#;

    let ns = compile_soroban(src);
    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].message,
        "recursive structs are not supported on the Soroban target"
    );
    assert_eq!(errors[0].notes.len(), 1);
    assert!(errors[0].notes[0].message.contains("recursive field"));
}

#[test]
fn recursive_struct_via_mapping() {
    let src = r#"contract C {
    struct S {
        uint32 z;
        mapping(uint8 => S) recursive;
    }

    function f() public pure returns (uint32) {
        return 1;
    }
}"#;

    let ns = compile_soroban(src);
    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].message,
        "recursive structs are not supported on the Soroban target"
    );
    assert_eq!(errors[0].notes.len(), 1);
    assert!(errors[0].notes[0].message.contains("recursive field"));
}

#[test]
fn recursive_struct_memory_conversion() {
    let src = r#"contract C {
    struct Tree {
        Tree[] children;
        uint256 data;
    }

    Tree storageTree;

    function run() public returns (uint256) {
        Tree memory t = storageTree;
        return t.data;
    }
}"#;

    let ns = compile_soroban(src);
    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].message,
        "recursive structs are not supported on the Soroban target"
    );
}

#[test]
fn recursive_struct_by_value_reports_infinite_size() {
    let src = r#"contract C {
    struct S {
        S s;
    }

    function f() public pure returns (uint256) {
        return 1;
    }
}"#;

    let ns = compile_soroban(src);
    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].message, "struct 'S' has infinite size");
    assert!(errors[0].notes[0].message.contains("recursive field"));
}

#[test]
fn non_recursive_nested_struct_compiles() {
    let src = r#"contract C {
    struct Inner {
        uint64 value;
    }

    struct Outer {
        Inner inner;
        uint64 id;
    }

    function f() public pure returns (uint64) {
        Outer memory o = Outer(Inner(7), 1);
        return o.inner.value + o.id;
    }
}"#;

    let ns = compile_soroban(src);
    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();

    assert!(errors.is_empty(), "{errors:?}");
}
