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
fn address_integer_and_bytes_casts_are_rejected() {
    let cases = [
        (
            r#"contract C { function f(address a) public pure returns (uint160) { return uint160(a); } }"#,
            "conversion from address to uint160 is not supported on Soroban",
        ),
        (
            r#"contract C { function f(address a) public pure returns (uint256) { return uint256(a); } }"#,
            "conversion from address to uint256 is not supported on Soroban",
        ),
        (
            r#"contract C { function f(address a) public pure returns (bytes32) { return bytes32(a); } }"#,
            "conversion from address to bytes32 is not supported on Soroban",
        ),
        (
            r#"contract C { function f(uint160 x) public pure returns (address) { return address(x); } }"#,
            "conversion from uint160 to address is not supported on Soroban",
        ),
        (
            r#"contract C { function f(bytes32 b) public pure returns (address) { return address(b); } }"#,
            "conversion from bytes32 to address is not supported on Soroban",
        ),
        (
            r#"contract C { function f() public pure returns (address) { return address(0); } }"#,
            "conversion from uint8 to address is not supported on Soroban",
        ),
    ];

    for (src, expected) in cases {
        let ns = compile_soroban(src);
        let errors = ns
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.level == Level::Error)
            .collect::<Vec<_>>();
        assert_eq!(errors.len(), 1, "source: {src}, errors: {errors:?}");
        assert_eq!(errors[0].message, expected);
    }
}
