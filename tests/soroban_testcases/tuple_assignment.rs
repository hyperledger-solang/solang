// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::FromVal;

const SRC: &str = r#"contract test {
    uint64 x;
    uint64 y;
    uint64 z;
    uint64[] arr;
    uint64[] arr2;

    // Regression test for #2159: a bare storage variable on the right-hand
    // side of a tuple assignment must be loaded, not copied as its slot.
    function repro() public returns (bool) {
        x = 7;
        uint64 a;
        uint64 b;
        (a, b) = (x, x + 1);
        return a == 7 && b == 8;
    }

    function declared() public returns (bool) {
        x = 7;
        (uint64 a, uint64 b) = (x, x + 1);
        return a == 7 && b == 8;
    }

    function swap_storage() public returns (bool) {
        x = 3;
        y = 4;
        (x, y) = (y, x);
        return x == 4 && y == 3;
    }

    function three_way() public returns (bool) {
        x = 1;
        y = 2;
        z = 3;
        (x, y, z) = (z, x, y);
        return x == 3 && y == 1 && z == 2;
    }

    function mixed() public returns (bool) {
        x = 10;
        uint64 a;
        uint64 b;
        uint64 c;
        (a, b, c) = (1, x, x + 2);
        return a == 1 && b == 10 && c == 12;
    }

    // A storage reference on the left must stay a reference: writing
    // through it writes to the original storage array.
    function storage_ref_decl() public returns (bool) {
        arr.push(5);
        (uint64[] storage r, uint64 n) = (arr, 9);
        r.push(6);
        return n == 9 && arr.length == 2 && arr[0] == 5 && arr[1] == 6;
    }

    function storage_ref_assign() public returns (bool) {
        arr.push(1);
        arr2.push(2);
        uint64[] storage r = arr;
        uint64 n;
        (r, n) = (arr2, 7);
        r.push(3);
        return n == 7 && arr.length == 1 && arr2.length == 2 && arr2[1] == 3;
    }
}"#;

fn call_bool(runtime: &crate::SorobanEnv, name: &str) -> bool {
    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, name, vec![]);
    bool::from_val(&runtime.env, &res)
}

#[test]
fn tuple_assignment_from_storage() {
    let runtime = build_solidity(SRC, |_| {});

    assert!(call_bool(&runtime, "repro"), "repro");
    assert!(call_bool(&runtime, "declared"), "declared");
    assert!(call_bool(&runtime, "swap_storage"), "swap_storage");
    assert!(call_bool(&runtime, "three_way"), "three_way");
    assert!(call_bool(&runtime, "mixed"), "mixed");
}

#[test]
fn tuple_assignment_keeps_storage_references() {
    // Separate runtimes: both functions mutate the same storage arrays.
    let runtime = build_solidity(SRC, |_| {});
    assert!(call_bool(&runtime, "storage_ref_decl"), "storage_ref_decl");

    let runtime = build_solidity(SRC, |_| {});
    assert!(
        call_bool(&runtime, "storage_ref_assign"),
        "storage_ref_assign"
    );
}

#[test]
fn tuple_assignment_widens_storage_value() {
    // Loading must compose with the usual implicit conversion.
    let runtime = build_solidity(
        r#"contract test {
            uint32 small;

            function f() public returns (uint64) {
                small = 42;
                uint64 a;
                uint64 b;
                (a, b) = (small, small + 1);
                return a * 100 + b;
            }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, "f", vec![]);
    assert_eq!(u64::from_val(&runtime.env, &res), 4243);
}
