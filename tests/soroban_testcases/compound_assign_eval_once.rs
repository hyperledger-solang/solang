// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, Val, Vec as SorobanVec};

#[test]
fn compound_assign_evaluates_subscript_index_once() {
    let src = r#"
contract C {
    uint32[] persistent arr;
    mapping(uint32 => uint32) persistent m;
    uint32 persistent calls = 0;

    function idx() internal returns (uint32) {
        calls += 1;
        return 0;
    }

    function next_idx() internal returns (uint32) {
        uint32 cur = calls;
        calls += 1;
        return cur;
    }

    function test_storage_array() public returns (uint32, uint32) {
        arr.push(10);
        calls = 0;
        arr[idx()] += 5;
        return (calls, arr[0]);
    }

    function test_mapping() public returns (uint32, uint32) {
        m[0] = 10;
        calls = 0;
        m[idx()] += 5;
        return (calls, m[0]);
    }

    function test_memory_array() public returns (uint32, uint32) {
        uint32[] memory mem = new uint32[](2);
        mem[0] = 10;
        calls = 0;
        mem[idx()] += 5;
        return (calls, mem[0]);
    }

    function test_stateful_index() public returns (uint32, uint32, uint32) {
        arr.push(20);
        arr[0] = 10;
        arr[1] = 20;
        calls = 0;
        arr[next_idx()] += 5;
        return (calls, arr[0], arr[1]);
    }
}
"#;

    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    for name in ["test_storage_array", "test_mapping", "test_memory_array"] {
        let v = SorobanVec::<Val>::from_val(env, &runtime.invoke_contract(addr, name, vec![]));
        let got = (
            u32::from_val(env, &v.get(0).unwrap()),
            u32::from_val(env, &v.get(1).unwrap()),
        );
        assert_eq!(got, (1, 15), "{name}: expected (calls=1, val=15)");
    }

    let v = SorobanVec::<Val>::from_val(
        env,
        &runtime.invoke_contract(addr, "test_stateful_index", vec![]),
    );
    let got = (
        u32::from_val(env, &v.get(0).unwrap()),
        u32::from_val(env, &v.get(1).unwrap()),
        u32::from_val(env, &v.get(2).unwrap()),
    );
    assert_eq!(got, (1, 15, 20), "stateful index must not corrupt arr[1]");
}
