// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, Val, Vec as SorobanVec};

#[test]
fn copy_nested_fixed_array_element_to_storage() {
    let src = r#"
contract C {
    uint8[2][2] persistent a;

    function test(uint8[2][2][2] memory _a) public {
        a = _a[0];
    }

    function get(uint32 i, uint32 j) public view returns (uint8) {
        return a[i][j];
    }
}
"#;

    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let mut r00: SorobanVec<Val> = SorobanVec::new(env);
    r00.push_back(1u32.into_val(env));
    r00.push_back(2u32.into_val(env));

    let mut r01: SorobanVec<Val> = SorobanVec::new(env);
    r01.push_back(3u32.into_val(env));
    r01.push_back(4u32.into_val(env));

    let mut m0: SorobanVec<Val> = SorobanVec::new(env);
    m0.push_back(r00.into_val(env));
    m0.push_back(r01.into_val(env));

    let mut r10: SorobanVec<Val> = SorobanVec::new(env);
    r10.push_back(5u32.into_val(env));
    r10.push_back(6u32.into_val(env));

    let mut r11: SorobanVec<Val> = SorobanVec::new(env);
    r11.push_back(7u32.into_val(env));
    r11.push_back(8u32.into_val(env));

    let mut m1: SorobanVec<Val> = SorobanVec::new(env);
    m1.push_back(r10.into_val(env));
    m1.push_back(r11.into_val(env));

    let mut cube: SorobanVec<Val> = SorobanVec::new(env);
    cube.push_back(m0.into_val(env));
    cube.push_back(m1.into_val(env));

    runtime.invoke_contract(addr, "test", vec![cube.into_val(env)]);

    let v00 = u32::from_val(
        env,
        &runtime.invoke_contract(addr, "get", vec![0u32.into_val(env), 0u32.into_val(env)]),
    );
    let v01 = u32::from_val(
        env,
        &runtime.invoke_contract(addr, "get", vec![0u32.into_val(env), 1u32.into_val(env)]),
    );
    let v10 = u32::from_val(
        env,
        &runtime.invoke_contract(addr, "get", vec![1u32.into_val(env), 0u32.into_val(env)]),
    );
    let v11 = u32::from_val(
        env,
        &runtime.invoke_contract(addr, "get", vec![1u32.into_val(env), 1u32.into_val(env)]),
    );
    assert_eq!((v00, v01, v10, v11), (1, 2, 3, 4));
}
