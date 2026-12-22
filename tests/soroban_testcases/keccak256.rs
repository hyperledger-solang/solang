use crate::build_solidity;
use soroban_sdk::{Bytes, BytesN, IntoVal, TryFromVal, Val};

#[test]
fn keccak256_basic() {
    let runtime = build_solidity(
        r#"contract Keccak256HashTest {
            function hash(bytes memory input) public pure returns (bytes32) {
                return keccak256(input);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();

    let input = Bytes::from_slice(&runtime.env, b"hello_world");
    let result = runtime.invoke_contract(addr, "hash", vec![input.into_val(&runtime.env)]);

    let result_bytes = BytesN::<32>::try_from_val(&runtime.env, &result).unwrap();

    let expected = BytesN::<32>::from_array(
        &runtime.env,
        &hex::decode("5b07e077a81ffc6b47435f65a8727bcc542bc6fc0f25a56210efb1a74b88a5ae")
            .unwrap()
            .try_into()
            .unwrap(),
    );

    assert_eq!(result_bytes, expected);
}

// Regression test for #2158: keccak256(bytes(string variable)) trapped at
// runtime because the bytes(string) conversion was elided, so a Soroban
// String object was passed to the hash host function expecting Bytes.
#[test]
fn keccak256_of_string_variable() {
    let runtime = build_solidity(
        r#"contract KeccakStringTest {
            string[] a;
            string s;

            function setup() public {
                a.push("abc");
                s = "abc";
            }

            function hash_array_element() public view returns (bytes32) {
                return keccak256(bytes(a[0]));
            }

            function hash_storage_string() public view returns (bytes32) {
                return keccak256(bytes(s));
            }

            function hash_memory_string() public pure returns (bytes32) {
                string memory m = "abc";
                return keccak256(bytes(m));
            }

            function sha256_of_string() public view returns (bytes32) {
                return sha256(bytes(s));
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);

    // keccak256("abc")
    let expected_keccak = BytesN::<32>::from_array(
        &runtime.env,
        &hex::decode("4e03657aea45a94fc7d47ba826c8d667c0d1e6e33a64a036ec44f58fa12d6c45")
            .unwrap()
            .try_into()
            .unwrap(),
    );
    for func in [
        "hash_array_element",
        "hash_storage_string",
        "hash_memory_string",
    ] {
        let result: Val = runtime.invoke_contract(addr, func, vec![]);
        let result_bytes = BytesN::<32>::try_from_val(&runtime.env, &result).unwrap();
        assert_eq!(result_bytes, expected_keccak, "{func}");
    }

    // sha256("abc")
    let result: Val = runtime.invoke_contract(addr, "sha256_of_string", vec![]);
    let result_bytes = BytesN::<32>::try_from_val(&runtime.env, &result).unwrap();
    let expected_sha = BytesN::<32>::from_array(
        &runtime.env,
        &hex::decode("ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad")
            .unwrap()
            .try_into()
            .unwrap(),
    );
    assert_eq!(result_bytes, expected_sha);
}
