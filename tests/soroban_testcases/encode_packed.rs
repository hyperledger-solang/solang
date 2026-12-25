// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, compile_soroban};
use solang_parser::diagnostics::Level;
use soroban_sdk::{
    testutils::Address as _, Address, Bytes, BytesN, FromVal, IntoVal, String, I256,
};

// `abi.encodePacked()` returned the host handles of the arguments, like `abi.encode()`, so the
// hashes of equal strings were different.

#[test]
fn equal_strings_have_equal_hashes() {
    let runtime = build_solidity(
        r#"contract C {
            function same(string memory a, string memory b) public pure returns (bool) {
                return keccak256(abi.encodePacked(a)) == keccak256(abi.encodePacked(b));
            }
        }"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for (a, b) in [("stellar", "stellar"), ("stellar", "soroban"), ("", "")] {
        let args = vec![
            String::from_str(env, a).into_val(env),
            String::from_str(env, b).into_val(env),
        ];
        let res = runtime.invoke_contract(addr, "same", args);
        assert_eq!(bool::from_val(env, &res), a == b, "{a:?} {b:?}");
    }
}

#[test]
fn values_have_their_declared_width() {
    let runtime = build_solidity(
        r#"contract C {
            enum Color { Red, Green, Blue }
            type Id is uint32;

            function integers(uint8 a, uint24 b, uint64 c, int16 d, int128 e) public pure returns (bytes memory) {
                return abi.encodePacked(a, b, c, d, e);
            }
            function others(bool a, Color b, bytes3 c, bytes1 d, uint32 e) public pure returns (bytes memory) {
                return abi.encodePacked(a, b, c, d, Id.wrap(e));
            }
            function dynamic(string memory a, bytes memory b) public pure returns (bytes memory) {
                return abi.encodePacked(a, uint16(0xff00), b);
            }
            function constants() public pure returns (bytes memory) {
                int16 x = -2;
                return abi.encodePacked(x, int8(-1), true, Color.Blue, bytes2(0x0102), "ab", hex"ff", uint256(7));
            }
            function empty() public pure returns (bytes memory) {
                return abi.encodePacked();
            }
            function copy(bytes memory a) public pure returns (bytes memory) {
                bytes memory b = abi.encodePacked(a);
                b[0] = 0xff;
                return abi.encodePacked(a, b);
            }
        }"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();
    let check = |function, args, expected: &str| {
        let res = runtime.invoke_contract(addr, function, args);
        assert_eq!(
            Bytes::from_val(env, &res),
            Bytes::from_slice(env, &hex::decode(expected).unwrap()),
            "{function}"
        );
    };

    check(
        "integers",
        vec![
            1u32.into_val(env),
            0x020304u32.into_val(env),
            5u64.into_val(env),
            (-2i32).into_val(env),
            (-3i128).into_val(env),
        ],
        "010203040000000000000005fffefffffffffffffffffffffffffffffffd",
    );
    check(
        "others",
        vec![
            true.into_val(env),
            2u32.into_val(env),
            BytesN::from_array(env, &[0x0a, 0x0b, 0x0c]).into_val(env),
            BytesN::from_array(env, &[0x0d]).into_val(env),
            0x01020304u32.into_val(env),
        ],
        "01020a0b0c0d01020304",
    );
    check(
        "dynamic",
        vec![
            String::from_str(env, "ab").into_val(env),
            Bytes::from_slice(env, &[1, 2, 3]).into_val(env),
        ],
        "6162ff00010203",
    );
    check(
        "constants",
        vec![],
        "fffeff010201026162ff0000000000000000000000000000000000000000000000000000000000000007",
    );
    check("empty", vec![], "");
    // the result does not share memory with the argument
    check(
        "copy",
        vec![Bytes::from_slice(env, &[1, 2]).into_val(env)],
        "0102ff02",
    );
}

#[test]
fn values_in_storage() {
    let runtime = build_solidity(
        r#"contract C {
            string name = "ab";
            uint16 number = 0x0102;
            mapping(uint32 => bytes4) tags;

            function f() public returns (bytes memory) {
                tags[1] = 0x0a0b0c0d;
                return abi.encodePacked(name, number, tags[1]);
            }
        }"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "f", vec![]);
    assert_eq!(
        Bytes::from_val(env, &res),
        Bytes::from_slice(env, &[0x61, 0x62, 1, 2, 0x0a, 0x0b, 0x0c, 0x0d])
    );
}

// from solc: semanticTests/builtinFunctions/keccak256_packed.sol and
// semanticTests/builtinFunctions/iterated_keccak256_with_bytes.sol
#[test]
fn hashes_are_the_same_as_with_solc() {
    let runtime = build_solidity(
        r#"contract C {
            bytes data;

            function f(int256 _input) public returns (bytes32 hash) {
                uint24 b = 65536;
                uint c = 256;
                bytes32 input = bytes32(uint256(_input));
                return keccak256(abi.encodePacked(uint8(8), input, b, input, c));
            }

            function foo() public returns (bytes32) {
                data.push("x");
                data.push("y");
                data.push("z");
                return keccak256(abi.encodePacked("b", keccak256(data), "a"));
            }
        }"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for (input, expected) in [
        (
            4,
            "d270285b9966fefc715561efcd09d5b6a8deb15596f7c53cb4a1bb73aa55ac3a",
        ),
        (
            -1,
            "bc78b45e0db67af5af72e4ab62757c67aefa7388cdf0c4e74f8b5fe9dd5d9d13",
        ),
    ] {
        let args = vec![I256::from_i32(env, input).into_val(env)];
        let res = runtime.invoke_contract(addr, "f", args);
        assert_eq!(
            Bytes::from_val(env, &res),
            Bytes::from_slice(env, &hex::decode(expected).unwrap())
        );
    }

    let res = runtime.invoke_contract(addr, "foo", vec![]);
    let expected = "b338eefce206f9f57b83aa738deecd5326dc4b72dd81ee6a7c621a6facb7acdc";
    assert_eq!(
        Bytes::from_val(env, &res),
        Bytes::from_slice(env, &hex::decode(expected).unwrap())
    );
}

#[test]
fn address_as_xdr() {
    let runtime = build_solidity(
        r#"contract C {
            function same(address a, address b) public returns (bool) {
                return keccak256(abi.encodePacked(to_xdr(a), "x")) == keccak256(abi.encodePacked(to_xdr(b), "x"));
            }
        }"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();
    let (a, b) = (Address::generate(env), Address::generate(env));

    let res = runtime.invoke_contract(addr, "same", vec![a.into_val(env), a.into_val(env)]);
    assert!(bool::from_val(env, &res));
    let res = runtime.invoke_contract(addr, "same", vec![a.into_val(env), b.into_val(env)]);
    assert!(!bool::from_val(env, &res));
}

#[test]
fn other_types_are_rejected() {
    let hint = ". Use 'to_xdr' to get its bytes";

    for (ty, name, hint) in [
        ("address", "address", hint),
        ("C", "contract C", hint),
        ("uint32[] memory", "uint32[]", hint),
        ("S memory", "struct C.S", hint),
        ("function() external", "function() external", ""),
    ] {
        let ns = compile_soroban(&format!(
            "contract C {{
                struct S {{ uint32 a; }}
                function f({ty} x) internal pure returns (bytes memory) {{
                    return abi.encodePacked(x);
                }}
            }}"
        ));
        let errors: Vec<_> = ns
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.level == Level::Error)
            .map(|diagnostic| diagnostic.message.as_str())
            .collect();

        assert_eq!(
            errors,
            [format!(
                "type '{name}' is not supported by 'abi.encodePacked' on Soroban{hint}"
            )]
        );
    }
}
