// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::testutils::Events as _;
use soroban_sdk::{FromVal, IntoVal, Map, Symbol, Val};

#[test]
fn i32_u32_encode_decode_roundtrip() {
    let runtime = build_solidity(
        r#"contract test {
            function id_u(uint32 a) public pure returns (uint32) { return a; }
            function id_i(int32 a) public pure returns (int32) { return a; }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    for v in [
        0u32,
        1,
        255,
        65535,
        (1 << 31) - 1,
        1 << 31,
        u32::MAX - 1,
        u32::MAX,
    ] {
        let res = runtime.invoke_contract(addr, "id_u", vec![v.into_val(env)]);
        assert_eq!(
            u32::from_val(env, &res),
            v,
            "uint32 roundtrip failed for {v}"
        );
    }

    for v in [
        0i32,
        1,
        -1,
        127,
        -128,
        (1 << 30) - 1,
        -(1 << 30),
        i32::MAX,
        i32::MIN,
    ] {
        let res = runtime.invoke_contract(addr, "id_i", vec![v.into_val(env)]);
        assert_eq!(
            i32::from_val(env, &res),
            v,
            "int32 roundtrip failed for {v}"
        );
    }
}

#[test]
fn i32_u32_arithmetic_bitwise_and_overflow_reverts() {
    let runtime = build_solidity(
        r#"contract test {
            function u_add(uint32 a, uint32 b) public pure returns (uint32) { return a + b; }
            function u_sub(uint32 a, uint32 b) public pure returns (uint32) { return a - b; }
            function u_mul(uint32 a, uint32 b) public pure returns (uint32) { return a * b; }
            function u_div(uint32 a, uint32 b) public pure returns (uint32) { return a / b; }
            function i_add(int32 a, int32 b) public pure returns (int32) { return a + b; }
            function i_sub(int32 a, int32 b) public pure returns (int32) { return a - b; }
            function i_sar(int32 a, uint32 s) public pure returns (int32) { return a >> s; }
            function u_bit(uint32 a, uint32 b) public pure returns (uint32) { return (a & b) ^ (a | b); }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    assert_eq!(
        u32::from_val(
            env,
            &runtime.invoke_contract(
                addr,
                "u_add",
                vec![u32::MAX.into_val(env), 0u32.into_val(env)]
            )
        ),
        u32::MAX
    );
    assert_eq!(
        u32::from_val(
            env,
            &runtime.invoke_contract(
                addr,
                "u_sub",
                vec![10u32.into_val(env), 10u32.into_val(env)]
            )
        ),
        0
    );
    assert_eq!(
        u32::from_val(
            env,
            &runtime.invoke_contract(
                addr,
                "u_mul",
                vec![65535u32.into_val(env), 65537u32.into_val(env)]
            )
        ),
        u32::MAX
    );
    assert_eq!(
        u32::from_val(
            env,
            &runtime.invoke_contract(
                addr,
                "u_div",
                vec![u32::MAX.into_val(env), 3u32.into_val(env)]
            )
        ),
        u32::MAX / 3
    );
    assert_eq!(
        i32::from_val(
            env,
            &runtime.invoke_contract(
                addr,
                "i_add",
                vec![i32::MIN.into_val(env), i32::MAX.into_val(env)]
            )
        ),
        -1
    );
    assert_eq!(
        i32::from_val(
            env,
            &runtime.invoke_contract(
                addr,
                "i_sar",
                vec![(-16i32).into_val(env), 2u32.into_val(env)]
            )
        ),
        -4
    );
    assert_eq!(
        u32::from_val(
            env,
            &runtime.invoke_contract(
                addr,
                "u_bit",
                vec![0xF0F0u32.into_val(env), 0x0FF0u32.into_val(env)]
            )
        ),
        0xFF00
    );

    // Checked overflow, underflow, and division by zero must revert.
    assert!(env
        .try_invoke_contract::<Val, Val>(
            addr,
            &Symbol::new(env, "u_add"),
            soroban_sdk::vec![env, u32::MAX.into_val(env), 1u32.into_val(env)]
        )
        .is_err());
    assert!(env
        .try_invoke_contract::<Val, Val>(
            addr,
            &Symbol::new(env, "u_sub"),
            soroban_sdk::vec![env, 0u32.into_val(env), 1u32.into_val(env)]
        )
        .is_err());
    assert!(env
        .try_invoke_contract::<Val, Val>(
            addr,
            &Symbol::new(env, "u_div"),
            soroban_sdk::vec![env, 1u32.into_val(env), 0u32.into_val(env)]
        )
        .is_err());
    assert!(env
        .try_invoke_contract::<Val, Val>(
            addr,
            &Symbol::new(env, "i_sub"),
            soroban_sdk::vec![env, i32::MIN.into_val(env), 1i32.into_val(env)]
        )
        .is_err());
}

#[test]
fn i32_u32_storage_collections_and_events() {
    let runtime = build_solidity(
        r#"contract test {
            struct Pair { uint32 u; int32 i; }
            uint32 public instance inst_u = 7;
            int32 public temporary temp_i = -9;
            uint32[] persistent arr;
            mapping(int32 => uint32) persistent m;

            event Log32(uint32 indexed u, int32 i);

            function run(int32 k, uint32 v) public returns (uint32, int32) {
                arr.push(v);
                m[k] = v + 1;
                Pair memory p = Pair(m[k], k);
                emit Log32(p.u, p.i);
                return (arr[0] + inst_u, p.i + temp_i);
            }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(
        addr,
        "run",
        vec![(-5i32).into_val(env), 100u32.into_val(env)],
    );
    assert_eq!(<(u32, i32)>::from_val(env, &res), (107, -14));

    let events = env.events().all();
    assert_eq!(events.len(), 1);
    let (_, topics, data) = events.get(0).unwrap();
    assert_eq!(topics.len(), 2);
    assert_eq!(
        Symbol::from_val(env, &topics.get(0).unwrap()),
        Symbol::new(env, "Log32")
    );
    assert_eq!(u32::from_val(env, &topics.get(1).unwrap()), 101);
    let i_val = Map::<Symbol, Val>::from_val(env, &data)
        .get(Symbol::new(env, "i"))
        .unwrap();
    assert_eq!(i32::from_val(env, &i_val), -5);
}
