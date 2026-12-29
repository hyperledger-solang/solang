// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

/// The value stored at the end of an `if` is read after it, so the store is needed. There is another
/// `if` or a loop before the store, which means that the store is in a later block than the load.
#[test]
fn store_after_nested_block() {
    let runtime = build_solidity(
        r#"contract C {
            uint32 total;
            uint32 large;
            int32 balance;
            bool open;

            function deposit(uint32 amount) public returns (uint32) {
                if (amount > 10) {
                    if (amount > 100) {
                        large += 1;
                    }

                    total += amount;
                }

                total += 1;

                return total;
            }

            function after_loop(uint32 n) public returns (int32) {
                balance = 5;

                if (n > 0) {
                    for (uint32 i = 0; i < n; i++) {
                        large += 1;
                    }

                    balance = -20;
                }

                balance *= 2;

                return balance;
            }

            function in_loop(uint32 n) public returns (uint32) {
                total = 0;

                for (uint32 i = 0; i < n; i++) {
                    if (i > 0) {
                        if (i > 1) {
                            large += 1;
                        }

                        total += 10;
                    }

                    total += 1;
                }

                return total;
            }

            function toggle(uint32 n) public returns (bool) {
                open = false;

                if (n > 1) {
                    if (n > 2) {
                        large += 1;
                    }

                    open = true;
                }

                bool res = open;
                open = false;

                return res;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let call =
        |function: &str, arg: u32| runtime.invoke_contract(addr, function, vec![arg.into_val(env)]);

    // 0 + 20 + 1, then 21 + 200 + 1, then 222 + 1
    for (amount, total) in [(20, 21), (200, 222), (5, 223)] {
        assert_eq!(u32::from_val(env, &call("deposit", amount)), total);
    }

    for (n, balance) in [(0, 10), (3, -40)] {
        assert_eq!(i32::from_val(env, &call("after_loop", n)), balance);
    }

    for (n, total) in [(1, 1), (2, 12), (4, 34)] {
        assert_eq!(u32::from_val(env, &call("in_loop", n)), total);
    }

    for (n, open) in [(1, false), (2, true), (3, true)] {
        assert_eq!(bool::from_val(env, &call("toggle", n)), open);
    }
}
