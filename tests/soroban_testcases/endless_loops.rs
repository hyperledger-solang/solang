// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

/// The end of the body is not reachable, but `continue` goes to the next expression.
#[test]
fn body_ends_with_continue() {
    let runtime = build_solidity(
        r#"contract loops {
        function sum(uint64 n) public pure returns (uint64) {
            uint64 res = 0;
            for (uint64 i = 1; ; i++) {
                if (i > n) break;
                res += i;
                continue;
            }
            return res;
        }

        function odd(uint64 n) public pure returns (uint64) {
            uint64 res = 0;
            for (uint64 i = 0; ; i++) {
                if (i >= n) {
                    return res;
                } else if (i % 2 == 0) {
                    continue;
                } else {
                    res += i;
                    continue;
                }
            }
        }

        function once(uint64 n) public pure returns (uint64) {
            for (;; n++) {
                n += 5;
                break;
            }
            return n;
        }
    }"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for (function, arg, expected) in [
        ("sum", 4_u64, 10_u64),
        ("sum", 0, 0),
        ("odd", 6, 9),
        ("once", 1, 6),
    ] {
        let res = runtime.invoke_contract(addr, function, vec![arg.into_val(env)]);
        assert_eq!(u64::from_val(env, &res), expected, "{function}({arg})");
    }
}
