// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use num_bigint::BigUint;
use num_traits::One;
use soroban_sdk::{FromVal, IntoVal, I256, U256};

/// The expected values in these tests are what the EVM returns for the same contracts.
fn u256(value: &U256) -> BigUint {
    BigUint::from_bytes_be(&value.to_be_bytes().iter().collect::<Vec<u8>>())
}

#[test]
fn values_from_different_branches() {
    // There are two ways to get a = 2**40, and two ways to get b = 2**40. All four combinations of a
    // and b can be there after the second `if`
    let runtime = build_solidity(
        r#"contract c {
            function calc(bool x, bool y) public pure returns (uint256) {
                uint256 a = 2 ** 40;
                uint256 b = 2 ** 40;

                if (x) {
                    a = 1;
                }

                if (y) {
                    b = 1;
                }

                uint256 c = a * b;

                if (x) {
                    c += 1;
                }

                return c * 3;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = addr.env();
    let one = BigUint::one();

    for (x, y, expected) in [
        (true, true, BigUint::from(6u32)),
        (true, false, ((&one << 40u32) + 1u32) * 3u32),
        (false, true, (&one << 40u32) * 3u32),
        (false, false, (&one << 80u32) * 3u32),
    ] {
        let res = runtime.invoke_contract(addr, "calc", vec![x.into_val(env), y.into_val(env)]);

        assert_eq!(u256(&U256::from_val(env, &res)), expected, "{x} {y}");
    }
}

#[test]
fn nested_loop_with_many_iterations() {
    // The inner loop has more iterations than the number of values which the strength reduce pass
    // keeps for a variable
    let runtime = build_solidity(
        r#"contract c {
            function total() public pure returns (uint256) {
                uint256 sum = 1;

                for (uint32 i = 0; i < 3; i++) {
                    sum = sum * 10;

                    for (uint32 j = 0; j < 150; j++) {
                        sum += 1e18;
                    }
                }

                return sum * 2;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = addr.env();

    let res = runtime.invoke_contract(addr, "total", vec![]);

    assert_eq!(
        u256(&U256::from_val(env, &res)),
        BigUint::from(33_300_000_000_000_000_002_000u128)
    );
}

#[test]
fn loop_condition_bounds() {
    // The number of iterations is known from the condition. Go up, down, with signed and unsigned
    // numbers, and with an exit from the middle of the loop
    let runtime = build_solidity(
        r#"contract c {
            function up() public pure returns (uint256 r) {
                for (uint256 i = 0; i < 90; i++) {
                    r += i * 1e18;
                }
            }

            function down() public pure returns (int256 r) {
                for (int256 i = 40; i >= -40; i--) {
                    r += (i - 1) * 1e18;
                }
            }

            function not_equal() public pure returns (uint256 r) {
                for (uint64 i = 7; i != 77; i += 7) {
                    r = r * 1000 + uint256(i);
                }
            }

            function leave(uint64 n) public pure returns (uint256 r) {
                r = 1;
                for (uint64 i = 0; i < 50; i++) {
                    if (n <= i) {
                        break;
                    }
                    r = r * 1000;
                }
                r = r * 5;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = addr.env();
    let ten = BigUint::from(10u32);

    let res = runtime.invoke_contract(addr, "up", vec![]);
    assert_eq!(
        u256(&U256::from_val(env, &res)),
        BigUint::from(4005u32) * ten.pow(18)
    );

    let res = runtime.invoke_contract(addr, "down", vec![]);
    assert_eq!(
        I256::from_val(env, &res),
        I256::from_i128(env, -81 * 10i128.pow(18))
    );

    let res = runtime.invoke_contract(addr, "not_equal", vec![]);
    assert_eq!(
        u256(&U256::from_val(env, &res)),
        BigUint::from(7_014_021_028_035_042_049_056_063_070u128)
    );

    for n in [0u64, 3, 20] {
        let res = runtime.invoke_contract(addr, "leave", vec![n.into_val(env)]);
        assert_eq!(
            u256(&U256::from_val(env, &res)),
            ten.pow(3 * n as u32) * 5u32,
            "{n}"
        );
    }
}
