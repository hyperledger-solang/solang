// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, SorobanEnv};
use soroban_sdk::{Bytes, FromVal, IntoVal, String, Val, Vec, U256};

fn build(source: &str) -> SorobanEnv {
    build_solidity(source, |_| {})
}

fn u256(runtime: &SorobanEnv, value: u128) -> Val {
    U256::from_u128(&runtime.env, value).into_val(&runtime.env)
}

fn bytes(runtime: &SorobanEnv, value: &[u8]) -> Val {
    Bytes::from_slice(&runtime.env, value).into_val(&runtime.env)
}

fn call_bytes(runtime: &SorobanEnv, function: &str, args: std::vec::Vec<Val>) -> std::vec::Vec<u8> {
    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, function, args);

    Bytes::from_val(&runtime.env, &res).iter().collect()
}

fn call_u64(runtime: &SorobanEnv, function: &str, args: std::vec::Vec<Val>) -> u64 {
    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, function, args);

    u64::from_val(&runtime.env, &res)
}

fn expect_revert(runtime: &SorobanEnv, function: &str, args: std::vec::Vec<Val>, reason: &str) {
    let addr = runtime.contracts.last().unwrap();
    let logs = runtime.invoke_contract_expect_error(addr, function, args);

    assert!(logs.iter().any(|log| log.contains(reason)), "{logs:?}");
}

#[test]
fn bytes_slices() {
    let runtime = build(
        r#"contract slices {
            function both(bytes calldata x, uint256 s, uint256 e) public returns (bytes memory) {
                return x[s:e];
            }

            function from(bytes calldata x, uint256 s) public returns (bytes memory) {
                return x[s:];
            }

            function to(bytes calldata x, uint256 e) public returns (bytes memory) {
                return x[:e];
            }

            function all(bytes calldata x) public returns (bytes memory) {
                return x[:];
            }

            function nested(bytes calldata x) public returns (bytes memory) {
                return x[1:][1:3][:1];
            }

            function use(bytes calldata x) public returns (uint64) {
                bytes4 selector = bytes4(x[:4]);
                bytes calldata rest = x[4:];

                assert(selector == 0x01020304);
                assert(keccak256(rest) == keccak256(hex"0506"));
                assert(keccak256(bytes.concat(x[5:], x[:1])) == keccak256(hex"0601"));

                return uint64(rest.length) * 10 + uint8(x[2:][1]);
            }

            function local_variables(bytes calldata x) public returns (bytes memory) {
                uint256 start = 1;
                uint8 end = uint8(x[3]);
                bytes calldata copy = x;

                return copy[start:end];
            }

            // The slice is shorter in each iteration
            function digits(bytes calldata x) public returns (uint64 res) {
                while (x.length > 0) {
                    res = res * 10 + uint8(x[0]);
                    x = x[1:];
                }
            }
        }"#,
    );

    let data = |runtime: &SorobanEnv| bytes(runtime, &[1, 2, 3, 4, 5, 6]);
    let both = |s: u128, e: u128| vec![data(&runtime), u256(&runtime, s), u256(&runtime, e)];

    assert_eq!(call_bytes(&runtime, "both", both(1, 3)), [2, 3]);
    assert_eq!(call_bytes(&runtime, "both", both(0, 6)), [1, 2, 3, 4, 5, 6]);
    assert!(call_bytes(&runtime, "both", both(0, 0)).is_empty());
    assert!(call_bytes(&runtime, "both", both(6, 6)).is_empty());

    let one = |n: u128| vec![data(&runtime), u256(&runtime, n)];

    assert_eq!(call_bytes(&runtime, "from", one(4)), [5, 6]);
    assert!(call_bytes(&runtime, "from", one(6)).is_empty());
    assert_eq!(call_bytes(&runtime, "to", one(2)), [1, 2]);
    assert!(call_bytes(&runtime, "to", one(0)).is_empty());

    assert_eq!(
        call_bytes(&runtime, "all", vec![data(&runtime)]),
        [1, 2, 3, 4, 5, 6]
    );
    assert_eq!(call_bytes(&runtime, "nested", vec![data(&runtime)]), [3]);
    assert_eq!(
        call_bytes(&runtime, "local_variables", vec![data(&runtime)]),
        [2, 3, 4]
    );
    assert_eq!(call_u64(&runtime, "use", vec![data(&runtime)]), 24);
    assert_eq!(call_u64(&runtime, "digits", vec![data(&runtime)]), 123456);

    let past_end = "slice ends after the end of the array";
    let past_start = "slice starts after its end";

    expect_revert(&runtime, "both", both(5, 7), past_end);
    expect_revert(&runtime, "both", both(3, 2), past_start);
    expect_revert(&runtime, "from", one(7), past_start);
    expect_revert(&runtime, "to", one(7), past_end);
    // These would be in bounds if the index was truncated to 32 or 64 bits
    expect_revert(&runtime, "both", both(1 << 32, (1 << 32) + 1), past_end);
    expect_revert(&runtime, "from", one(1 << 64), past_start);
    expect_revert(&runtime, "to", one(1 << 32), past_end);
}

#[test]
fn array_slices() {
    let runtime = build(
        r#"library Lib {
            function difference(uint64[] calldata x) internal pure returns (uint64) {
                return x[1] - x[0];
            }
        }

        contract slices {
            using Lib for uint64[];

            uint64[] stored;

            function sum(uint64[] calldata x) internal pure returns (uint64 res) {
                for (uint32 i = 0; i < x.length; i++) {
                    res += x[i];
                }
            }

            function sums(uint64[] calldata x, uint64 s, uint8 e) public returns (uint64) {
                return sum(x[s:e]) * 1000 + sum(x[s:]) * 100 + sum(x[:e]);
            }

            function element(uint64[] calldata x, uint256 i) public returns (uint64) {
                return x[1:3][i];
            }

            function difference(uint64[] calldata x) public returns (uint64) {
                return x[2:].difference();
            }

            // Changing the copy does not change the argument
            function memory_copy(uint64[] calldata x) public returns (uint64) {
                uint64[] memory copy = x[1:];
                copy[0] = 90;

                return copy[0] + x[1];
            }

            function store(uint64[] calldata x) public returns (uint64) {
                stored = x[1:3];

                return stored[0] * 10 + stored[1] + uint64(stored.length) * 1000;
            }
        }"#,
    );

    let data: Val = Vec::<u64>::from_array(&runtime.env, [1, 2, 3, 5]).into_val(&runtime.env);
    let sums = |s: u64, e: u32| vec![data, s.into_val(&runtime.env), e.into_val(&runtime.env)];

    assert_eq!(call_u64(&runtime, "sums", sums(1, 3)), 6006);
    assert_eq!(call_u64(&runtime, "sums", sums(4, 4)), 11);

    assert_eq!(
        call_u64(&runtime, "element", vec![data, u256(&runtime, 1)]),
        3
    );
    assert_eq!(call_u64(&runtime, "difference", vec![data]), 2);
    assert_eq!(call_u64(&runtime, "memory_copy", vec![data]), 92);
    assert_eq!(call_u64(&runtime, "store", vec![data]), 2023);

    // The third element of the argument exists, but it is not in the slice
    let addr = runtime.contracts.last().unwrap();
    assert!(runtime
        .env
        .try_invoke_contract::<Val, soroban_sdk::Error>(
            addr,
            &soroban_sdk::Symbol::new(&runtime.env, "element"),
            soroban_sdk::vec![&runtime.env, data, u256(&runtime, 2)],
        )
        .is_err());

    expect_revert(
        &runtime,
        "sums",
        sums(1, 5),
        "slice ends after the end of the array",
    );
}

#[test]
fn string_slices() {
    let runtime = build(
        r#"contract slices {
            function part(string calldata x, uint256 s, uint256 e) public returns (string memory) {
                return x[s:e];
            }

            function length(string calldata x) public returns (uint64) {
                return uint64(bytes(x[1:]).length);
            }
        }"#,
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();
    let hello: Val = String::from_str(env, "hello").into_val(env);

    let res = runtime.invoke_contract(
        addr,
        "part",
        vec![hello, u256(&runtime, 1), u256(&runtime, 4)],
    );
    assert_eq!(String::from_val(env, &res), String::from_str(env, "ell"));

    assert_eq!(call_u64(&runtime, "length", vec![hello]), 4);
}

/// The start and the end are evaluated once, from left to right, and the bounds are checked even if the
/// slice is not used
#[test]
fn evaluation() {
    let runtime = build(
        r#"contract slices {
            uint64 public count;

            function side_effects(bytes calldata x) public returns (bytes memory) {
                return x[count++:count++ + 2];
            }

            function unused(bytes calldata x, uint256 s) public returns (uint64) {
                x[s:];

                return 7;
            }

            function unused_variable(bytes calldata x, uint256 s) public returns (uint64) {
                bytes calldata y = x[s:];

                return 7;
            }
        }"#,
    );

    let data = bytes(&runtime, &[1, 2, 3, 4]);

    assert_eq!(call_bytes(&runtime, "side_effects", vec![data]), [1, 2, 3]);
    assert_eq!(call_u64(&runtime, "count", vec![]), 2);

    for function in ["unused", "unused_variable"] {
        let args = |s: u128| vec![data, u256(&runtime, s)];

        assert_eq!(call_u64(&runtime, function, args(4)), 7);
        expect_revert(&runtime, function, args(5), "slice starts after its end");
    }
}
