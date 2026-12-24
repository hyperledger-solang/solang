// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

/// The condition of a loop is evaluated on every iteration, so an assignment in the condition
/// must be seen by the next iteration. The loops also have a second way out, so that a wrong
/// result fails the test rather than running until the budget is exceeded.
#[test]
fn assignment_in_condition() {
    let runtime = build_solidity(
        r#"contract loops {
        function sum_until(uint64 n) public pure returns (uint64) {
            uint64 i = 0;
            uint64 sum = 0;
            while (i++ < n && sum < 10) {
                sum += i;
            }
            return sum * 100 + i;
        }

        function count_down(uint64 n) public pure returns (uint64) {
            uint64 rounds = 0;
            while (n-- > 1) {
                rounds += 1;
                if (rounds == 20) break;
            }
            return rounds;
        }

        function digits(uint64 n) public pure returns (uint64) {
            uint64 count = 1;
            while ((n /= 10) > 0) {
                count += 1;
                if (count == 20) break;
            }
            return count;
        }

        function for_condition(uint64 n) public pure returns (uint64) {
            uint64 sum = 0;
            for (uint64 i = 0; i++ < n;) {
                if (i == 2) continue;
                sum += i;
                if (sum > 50) break;
            }
            return sum;
        }

        function nested(uint64 n) public pure returns (uint64) {
            uint64 total = 0;
            uint64 left = 0;
            for (uint64 i = 1; i <= n; i++) {
                left = i;
                while (left-- > 1) {
                    total += 1;
                    if (total > 50) return total;
                }
            }
            return total;
        }
    }"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for (function, arg, expected) in [
        ("sum_until", 100_u64, 1005_u64),
        ("sum_until", 3, 604),
        ("sum_until", 0, 1),
        ("count_down", 5, 4),
        ("count_down", 1, 0),
        ("digits", 12345, 5),
        ("digits", 7, 1),
        ("for_condition", 6, 19),
        ("for_condition", 0, 0),
        ("nested", 5, 10),
    ] {
        let res = runtime.invoke_contract(addr, function, vec![arg.into_val(env)]);
        assert_eq!(u64::from_val(env, &res), expected, "{function}({arg})");
    }
}
