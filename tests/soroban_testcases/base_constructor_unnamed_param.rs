// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, Vec as SorobanVec};

#[test]
fn base_constructor_unnamed_param_preserves_eval_order() {
    let src = r#"
contract X is B, A {
    uint64[] persistent log;

    function record(uint64 v) internal returns (uint64) {
        log.push(v);
        return v;
    }

    constructor() A(record(1)) B(record(2)) {}

    function get_log() public view returns (uint64[] memory) {
        return log;
    }
}

contract A {
    constructor(uint64) {}
}

contract B {
    constructor(uint64) {}
}
"#;

    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, "get_log", vec![]);
    let values = SorobanVec::<u64>::from_val(&runtime.env, &res);
    assert_eq!(values.len(), 2);
    assert_eq!(values.get(0), Some(2));
    assert_eq!(values.get(1), Some(1));
}
