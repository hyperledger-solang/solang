// SPDX-License-Identifier: Apache-2.0
use crate::build_solidity;
use soroban_sdk::{Bytes, TryFromVal};

#[test]
fn storage_path_snapshots_keys_and_indices_before_mutation() {
    let src = r#"contract C {
        mapping(uint64 => bytes) public m;
        mapping(uint64 => mapping(uint64 => bytes)) public mm;
        bytes[] public arr;

        function test_map() public returns (bytes memory, bytes memory, uint64) {
            m[0] = hex"1122";
            m[1] = hex"3344";
            uint64 k = 0;
            m[k][uint32(k = 1)] = 0x99;
            return (m[0], m[1], k);
        }

        function test_nested_map() public returns (bytes memory, bytes memory, uint64) {
            mm[0][10] = hex"0102";
            mm[1][10] = hex"0304";
            uint64 k1 = 0;
            uint64 k2 = 10;
            mm[k1][k2][uint32(k1 = 1)] = 0xbb;
            return (mm[0][10], mm[1][10], k1);
        }

        function test_array() public returns (bytes memory, bytes memory, uint32) {
            arr.push(hex"1122");
            arr.push(hex"3344");
            uint32 i = 0;
            arr[i][uint32(i = 1)] = 0xaa;
            return (arr[0], arr[1], i);
        }
    }"#;

    let rt = build_solidity(src, |_| {});
    let a = &rt.contracts[0];
    let e = &rt.env;

    let r1 = rt.invoke_contract(a, "test_map", vec![]);
    assert_eq!(
        <(Bytes, Bytes, u64)>::try_from_val(e, &r1).unwrap(),
        (
            Bytes::from_slice(e, &[0x11, 0x99]),
            Bytes::from_slice(e, &[0x33, 0x44]),
            1
        )
    );

    let r2 = rt.invoke_contract(a, "test_nested_map", vec![]);
    assert_eq!(
        <(Bytes, Bytes, u64)>::try_from_val(e, &r2).unwrap(),
        (
            Bytes::from_slice(e, &[0x01, 0xbb]),
            Bytes::from_slice(e, &[0x03, 0x04]),
            1
        )
    );

    let r3 = rt.invoke_contract(a, "test_array", vec![]);
    assert_eq!(
        <(Bytes, Bytes, u32)>::try_from_val(e, &r3).unwrap(),
        (
            Bytes::from_slice(e, &[0x11, 0xaa]),
            Bytes::from_slice(e, &[0x33, 0x44]),
            1
        )
    );
}
