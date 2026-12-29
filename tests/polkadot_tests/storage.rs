// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use parity_scale_codec::{Decode, Encode};

#[test]
fn storage_load_on_return() {
    #[derive(Debug, PartialEq, Eq, Encode, Decode)]
    struct SStruct {
        f1: i32,
    }

    let mut runtime = build_solidity(
        r##"
contract foo {
    struct S { int32 f1; }
        S[] arr;

    function g() private returns (S storage, S storage) {
        return (arr[0], arr[1]);
    }

    function f() public returns (S, S) {
        S[] storage ptrArr = arr;
        ptrArr.push(S({f1: 1}));
        ptrArr.push(S({f1: 2}));
        return g();
    }
}
        "##,
    );

    runtime.function("f", Vec::new());

    assert_eq!(
        runtime.output(),
        [SStruct { f1: 1 }, SStruct { f1: 2 }].encode(),
    );
}

#[test]
fn storage_initializer_addr_type() {
    // The contracts storage initializer writes to the scratch buffer in the storage.
    let mut runtime = build_solidity(r#"contract C { address public owner = msg.sender; }"#);

    // But this must not overwrite the input length; deploy should not revert.
    runtime.constructor(0, Vec::new());
    assert!(runtime.output().is_empty());

    // Expect the storage initializer to work properly.
    runtime.function("owner", Vec::new());
    assert_eq!(runtime.output(), runtime.caller());
}

/// The value stored at the end of an `if` is read after it, so the store is needed. There is another `if`
/// before the store, which means that the store is in a later block than the load.
#[test]
fn store_after_nested_block() {
    let mut runtime = build_solidity(
        r#"contract C {
            uint64 total;
            uint64 large;
            bytes data;

            function deposit(uint64 amount) public returns (uint64) {
                if (amount > 10) {
                    if (amount > 100) {
                        large += 1;
                    }

                    total += amount;
                }

                total += 1;

                return total;
            }

            function push(uint64 n) public returns (bytes) {
                data = hex"01";

                if (n > 1) {
                    if (n > 2) {
                        large += 1;
                    }

                    data = hex"0203";
                }

                data.push(0x04);

                return data;
            }

            function pop(uint64 n) public returns (bytes) {
                data = hex"01";

                if (n > 1) {
                    if (n > 2) {
                        large += 1;
                    }

                    data = hex"0203";
                }

                data.pop();

                return data;
            }
        }"#,
    );

    runtime.constructor(0, Vec::new());

    for (amount, total) in [(20u64, 21u64), (200, 222), (5, 223)] {
        runtime.function("deposit", amount.encode());
        assert_eq!(runtime.output(), total.encode());
    }

    for (function, n, data) in [
        ("push", 1u64, vec![1u8, 4]),
        ("push", 2, vec![2, 3, 4]),
        ("pop", 1, vec![]),
        ("pop", 2, vec![2]),
    ] {
        runtime.function(function, n.encode());
        assert_eq!(runtime.output(), data.encode(), "{function} {n}");
    }
}
