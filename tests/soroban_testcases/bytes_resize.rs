// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

// Converting a local `bytesN` variable to another size is resolved to a shift and a
// truncation (or a zero extension and a shift). The variable inside the shift was not marked
// as read, so its assignment was removed as unused and the conversion read 0.

// from sorobench: cleanup/cleanup_bytes_types_shortening_OldCodeGen.sol
#[test]
fn shorten_local_fixed_bytes() {
    let runtime = build_solidity(
        r#"contract C {
    function literal() public pure returns (bool) {
        bytes4 x = 0xffffffff;
        bytes2 y = bytes2(x);
        return y == bytes2(0xffff);
    }

    function value(uint32 v) public pure returns (uint32) {
        bytes4 a = bytes4(v);
        bytes2 b = bytes2(a);
        return uint32(uint16(b));
    }

    function index(uint32 v) public pure returns (bool) {
        bytes4 a = bytes4(v);
        bytes2 b = bytes2(a);
        return b[0] == 0x12 && b[1] == 0x34;
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "literal", vec![]);
    assert!(bool::from_val(env, &res));

    let res = runtime.invoke_contract(addr, "value", vec![0x1234_5678_u32.into_val(env)]);
    assert_eq!(u32::from_val(env, &res), 0x1234);

    let res = runtime.invoke_contract(addr, "index", vec![0x1234_5678_u32.into_val(env)]);
    assert!(bool::from_val(env, &res));
}

#[test]
fn widen_local_fixed_bytes() {
    let runtime = build_solidity(
        r#"contract C {
    function value(uint32 v) public pure returns (uint32) {
        bytes2 a = bytes2(uint16(v));
        bytes4 b = bytes4(a);
        return uint32(b);
    }

    function wide(uint32 v) public pure returns (uint64) {
        bytes4 a = bytes4(v);
        return uint64(bytes8(a));
    }

    function index(uint32 v) public pure returns (bool) {
        bytes2 a = bytes2(uint16(v));
        bytes4 b = bytes4(a);
        return b[0] == 0x12 && b[1] == 0x34 && b[2] == 0 && b[3] == 0;
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "value", vec![0x1234_u32.into_val(env)]);
    assert_eq!(u32::from_val(env, &res), 0x1234_0000);

    let res = runtime.invoke_contract(addr, "wide", vec![0x1234_5678_u32.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 0x1234_5678_0000_0000);

    let res = runtime.invoke_contract(addr, "index", vec![0x1234_u32.into_val(env)]);
    assert!(bool::from_val(env, &res));
}
