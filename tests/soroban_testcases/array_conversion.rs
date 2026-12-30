// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, Val, U256};

/// Arrays which are assigned to a variable in contract storage can have shorter elements than the
/// variable, or less of them. The expected values are what the EVM returns for the same contract.
#[test]
fn assign_other_array_type_to_storage() {
    let runtime = build_solidity(
        r#"contract arrays {
                uint256[] numbers;
                int64[4] signed;
                bytes8[] words;
                int64[][3] nested;
                uint128[2][] pairs;
                uint32[] first = [1, 2, 3];
                uint64 a_guard = 77;

                function wider() public returns (uint64 r) {
                    uint8[] memory m = new uint8[](3);
                    m[0] = 255; m[1] = 7; m[2] = 9;
                    numbers = [uint256(1), 2, 3, 4, 5];
                    numbers = m;
                    r = uint64(numbers.length);
                    for (uint32 i = 0; i < numbers.length; i++) r = r * 1000 + uint64(numbers[i]);
                }

                function shorter() public returns (int64 r) {
                    signed = [int64(11), 12, 13, 14];
                    int16[2] memory m = [int16(-5), 6];
                    signed = m;
                    for (uint32 i = 0; i < 4; i++) r = r * 100 + signed[i];
                }

                function words_of() public returns (uint64 r) {
                    bytes2[2] memory m = [bytes2(0x1234), 0xabcd];
                    words = m;
                    r = uint64(words[0]) ^ (uint64(words[1]) >> 16) ^ uint64(words.length);
                }

                function inner() public returns (int64 r) {
                    int32[][2] memory m;
                    m[0] = new int32[](2);
                    m[1] = new int32[](1);
                    m[0][0] = -1; m[0][1] = 2; m[1][0] = 3;
                    nested[2].push(9);
                    nested = m;
                    for (uint32 i = 0; i < 3; i++) {
                        r = r * 10 + int64(uint64(nested[i].length));
                        for (uint32 j = 0; j < nested[i].length; j++) r = r * 100 + nested[i][j];
                    }
                }

                function push() public returns (uint64 r) {
                    uint16[2] memory m = [uint16(500), 600];
                    pairs.push(m);
                    uint8[1] memory n = [42];
                    pairs.push(n);
                    pairs[0][1] = 601;
                    r = uint64(pairs.length);
                    for (uint32 i = 0; i < pairs.length; i++) r = (r * 1000 + uint64(pairs[i][0])) * 1000 + uint64(pairs[i][1]);
                    r += m[1];
                }

                function between_variables() public returns (uint64 r) {
                    first.push(4);
                    numbers = first;
                    first[0] = 9;
                    r = uint64(numbers.length);
                    for (uint32 i = 0; i < numbers.length; i++) r = r * 10 + uint64(numbers[i]);
                    r = r * 100 + a_guard;
                }
            }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let call = |name: &str| -> Val { runtime.invoke_contract(addr, name, vec![]) };

    for (name, expected) in [
        ("wider", 3_255_007_009u64),
        ("words_of", 0x1234_abcd_0000_0002),
        ("push", 2_500_601_042_600),
        ("between_variables", 4_123_477),
    ] {
        assert_eq!(u64::from_val(addr.env(), &call(name)), expected, "{name}");
    }

    // the elements which are not in the memory array are zero
    assert_eq!(i64::from_val(addr.env(), &call("shorter")), -4_940_000);
    // lengths 2, 1 and 0
    assert_eq!(i64::from_val(addr.env(), &call("inner")), 199_021_030);
}

#[test]
fn assign_calldata_array_to_wider_storage_array() {
    let runtime = build_solidity(
        r#"contract arrays {
            uint128[] amounts;
            uint256[2][] pairs;

            function set(uint64[] calldata values) public returns (uint128) {
                amounts = values;
                return sum();
            }

            function set_pairs(uint64[2][] memory values) public returns (uint256 r) {
                pairs = values;
                for (uint32 i = 0; i < pairs.length; i++) {
                    r += pairs[i][0] * pairs[i][1];
                }
            }

            function sum() public view returns (uint128 r) {
                for (uint32 i = 0; i < amounts.length; i++) {
                    r += amounts[i];
                }
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = addr.env();

    for values in [vec![u64::MAX, u64::MAX, 3], vec![7], vec![]] {
        let expected: u128 = values.iter().map(|v| *v as u128).sum();
        let arg = soroban_sdk::Vec::from_slice(env, &values);

        let res = runtime.invoke_contract(addr, "set", vec![arg.into_val(env)]);
        assert_eq!(u128::from_val(env, &res), expected);

        // read it again in another call
        let res = runtime.invoke_contract(addr, "sum", vec![]);
        assert_eq!(u128::from_val(env, &res), expected);
    }

    let arg = soroban_sdk::vec![
        env,
        soroban_sdk::vec![env, 3u64, 4],
        soroban_sdk::vec![env, 5u64, 6]
    ];
    let res = runtime.invoke_contract(addr, "set_pairs", vec![arg.into_val(env)]);
    assert_eq!(U256::from_val(env, &res), U256::from_u32(env, 42));
}
