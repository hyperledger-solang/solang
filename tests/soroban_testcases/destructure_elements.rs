// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

const SRC: &str = r#"contract test {
    struct S {
        uint64 a;
        uint32 b;
    }

    mapping(uint64 => uint64) m;
    mapping(uint64 => S) structs;
    uint64[] arr;
    S s;
    uint64 x;
    uint64 instance y;
    bytes bs;
    bytes1 b0;
    bytes1 b1;
    string str;

    function pair() private pure returns (uint64, uint64) {
        return (5, 6);
    }

    // The reproduction from #2192.
    function mapping_elements() public returns (bool) {
        (m[1], m[2]) = (1, 2);
        return m[1] == 1 && m[2] == 2 && m[3] == 0;
    }

    function array_elements() public returns (bool) {
        arr.push(0);
        arr.push(0);
        arr.push(9);
        (arr[0], arr[1]) = (1, 2);
        return arr.length == 3 && arr[0] == 1 && arr[1] == 2 && arr[2] == 9;
    }

    function struct_fields() public returns (bool) {
        (s.a, s.b) = (1, 2);
        return s.a == 1 && s.b == 2;
    }

    function nested() public returns (bool) {
        (structs[1].a, structs[2].b) = (3, 4);
        return structs[1].a == 3 && structs[1].b == 0
            && structs[2].a == 0 && structs[2].b == 4;
    }

    function from_function() public returns (bool) {
        (m[7], x) = pair();
        return m[7] == 5 && x == 6;
    }

    function from_conditional(bool c) public returns (uint64) {
        (m[8], y) = c ? (1, 2) : (3, 4);
        return m[8] * 10 + y;
    }

    // Skipped fields, and locals and storage on the same left-hand side.
    function mixed() public returns (bool) {
        uint64 l;
        (l, , m[9], x) = (1, 2, 3, 4);
        return l == 1 && m[9] == 3 && x == 4;
    }

    // Every right-hand value is read before the first store.
    function swap_mapping() public returns (bool) {
        m[1] = 10;
        m[2] = 20;
        (m[1], m[2]) = (m[2], m[1]);
        return m[1] == 20 && m[2] == 10;
    }

    function swap_array() public returns (bool) {
        while (arr.length > 0) {
            arr.pop();
        }
        arr.push(10);
        arr.push(20);
        (arr[0], arr[1]) = (arr[1], arr[0]);
        return arr[0] == 20 && arr[1] == 10;
    }

    function memory_elements() public returns (bool) {
        x = 42;
        uint64[3] memory a;
        S memory t;
        (a[0], a[1], , a[2], t.a, t.b) = (1, x, 7, m[100], 5, 6);
        return a[0] == 1 && a[1] == 42 && a[2] == 0 && t.a == 5 && t.b == 6;
    }

    function memory_from_function() public returns (bool) {
        uint64[] memory a = new uint64[](2);
        (a[0], a[1]) = pair();
        return a[0] == 5 && a[1] == 6;
    }

    function swap_memory() public returns (bool) {
        uint64[2] memory a = [uint64(10), 20];
        (a[0], a[1]) = (a[1], a[0]);
        return a[0] == 20 && a[1] == 10;
    }

    // The old value of an element which is assigned in the same statement.
    function memory_read_before_store() public returns (bool) {
        uint64[2] memory a = [uint64(10), 20];
        uint64 l;
        (a[0], l) = (1, a[0]);
        return a[0] == 1 && l == 10;
    }

    function storage_bytes_elements() public returns (bool) {
        bs = hex"0102";
        (b0, b1) = (bs[1], bs[0]);
        (bytes1 l0, bytes1 l1) = (bs[0], bs[1]);
        return b0 == 0x02 && b1 == 0x01 && l0 == 0x01 && l1 == 0x02;
    }

    // A string literal has type bytesN until it is converted.
    function string_literals() public returns (bool) {
        (bs, str, x) = ("abc", "abcd", 1);
        (bytes memory l, uint64 n) = ("xyz", 2);
        return bs.length == 3 && bs[0] == 0x61 && bs[2] == 0x63 && str.length == 4
            && x == 1 && l.length == 3 && l[2] == 0x7a && n == 2;
    }

    function empty_literals() public returns (bool) {
        (bs, str) = ("abc", "abcd");
        (bs, str) = ("", "");
        return bs.length == 0 && str.length == 0;
    }

    function fixed_bytes_to_bytes() public returns (bool) {
        bytes4 v = 0x01020304;
        (bs, x) = (v, 1);
        return bs.length == 4 && bs[0] == 0x01 && bs[3] == 0x04;
    }

    function swap_memory_and_storage() public returns (bool) {
        uint64[2] memory a = [uint64(10), 20];
        m[1] = 30;
        (a[0], m[1]) = (m[1], a[0]);
        return a[0] == 30 && m[1] == 10;
    }

    // The indices and references on the left are evaluated before the first store.
    function index_assigned() public returns (bool) {
        uint64[3] memory a;
        uint64 i = 0;
        (i, a[i]) = (2, 9);
        bool memory_ok = i == 2 && a[0] == 9 && a[2] == 0;
        (a[i], i) = (8, 1);
        memory_ok = memory_ok && i == 1 && a[1] == 0 && a[2] == 8;

        x = 1;
        m[1] = 0;
        m[2] = 0;
        (x, m[x + 1]) = (5, 7);
        structs[1].a = 0;
        structs[5].a = 0;
        (x, structs[x].a) = (1, 6);
        return memory_ok && x == 1 && m[2] == 7 && m[6] == 0
            && structs[5].a == 6 && structs[1].a == 0;
    }

    function reference_assigned() public returns (bool) {
        uint64[2] memory a = [uint64(1), 2];
        uint64[2] memory b = [uint64(3), 4];
        uint64[2] memory old = a;
        (a, a[0]) = (b, 9);
        (a[1], a) = (8, old);
        return old[0] == 9 && old[1] == 2 && b[0] == 3 && b[1] == 8 && a[0] == 9;
    }

    function nested_index_assigned() public returns (bool) {
        uint64[2][2] memory a;
        uint64 i = 1;
        (i, a[i][i]) = (0, 5);
        return a[1][1] == 5 && a[0][0] == 0;
    }

    function next() private returns (uint64) {
        x += 1;
        return x;
    }

    // Each index is evaluated once, from left to right.
    function index_with_side_effect() public returns (bool) {
        x = 0;
        (m[next()], m[next()], m[next()]) = (4, 5, 6);
        return x == 3 && m[1] == 4 && m[2] == 5 && m[3] == 6;
    }

    // The values are stored from right to left. The first part is from the solc test
    // viaYul/local_tuple_assignment.sol.
    function same_element_twice() public returns (bool) {
        uint64[3] memory a;
        (a[0], a[1], , a[2], a[0]) = (1, 2, 3, 4, 42);
        (m[1], m[1]) = (1, 2);
        uint64 l;
        (l, l) = (1, 2);
        return a[0] == 1 && a[1] == 2 && a[2] == 4 && m[1] == 1 && l == 1;
    }
}"#;

#[test]
fn tuple_assignment_to_elements() {
    let runtime = build_solidity(SRC, |_| {});
    let addr = runtime.contracts.last().unwrap();

    for function in [
        "mapping_elements",
        "array_elements",
        "struct_fields",
        "nested",
        "from_function",
        "mixed",
        "swap_mapping",
        "swap_array",
        "memory_elements",
        "memory_from_function",
        "swap_memory",
        "memory_read_before_store",
        "swap_memory_and_storage",
        "storage_bytes_elements",
        "string_literals",
        "empty_literals",
        "fixed_bytes_to_bytes",
        "index_assigned",
        "reference_assigned",
        "nested_index_assigned",
        "index_with_side_effect",
        "same_element_twice",
    ] {
        let res = runtime.invoke_contract(addr, function, vec![]);
        assert!(bool::from_val(&runtime.env, &res), "{function}");
    }
}

#[test]
fn tuple_assignment_from_conditional() {
    let runtime = build_solidity(SRC, |_| {});
    let addr = runtime.contracts.last().unwrap();

    for (cond, expected) in [(true, 12u64), (false, 34u64)] {
        let res =
            runtime.invoke_contract(addr, "from_conditional", vec![cond.into_val(&runtime.env)]);
        assert_eq!(u64::from_val(&runtime.env, &res), expected);
    }
}
