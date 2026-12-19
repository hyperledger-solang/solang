// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::FromVal;

// Constant folding used arbitrary precision for `unchecked` arithmetic, so an intermediate
// result did not wrap around before the outer operation used it.

// from sorobench: cleanup/exp_cleanup_direct.sol
#[test]
fn unchecked_power_wraps_before_outer_power() {
    let runtime = build_solidity(
        r#"contract C {
    function f() public pure returns (uint8 x) {
        unchecked {
            return uint8(0)**uint8(uint8(2)**uint8(8));
        }
    }
}"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, "f", vec![]);

    // 2 ** 8 wraps to 0 in uint8, and 0 ** 0 is 1
    assert_eq!(u32::from_val(&runtime.env, &res), 1);
}

#[test]
fn unchecked_intermediate_results_wrap() {
    let runtime = build_solidity(
        r#"contract C {
    function add_div() public pure returns (uint8) {
        unchecked { return (uint8(255) + uint8(1)) / uint8(2); }
    }

    function signed_add_div() public pure returns (int8) {
        unchecked { return (int8(127) + int8(1)) / int8(2); }
    }

    function sub_shift() public pure returns (uint8) {
        unchecked { return (uint8(0) - uint8(1)) >> 4; }
    }

    function mul_mod() public pure returns (uint8) {
        unchecked { return (uint8(16) * uint8(17)) % uint8(7); }
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    // 255 + 1 wraps to 0
    let res = runtime.invoke_contract(addr, "add_div", vec![]);
    assert_eq!(u32::from_val(env, &res), 0);

    // 127 + 1 wraps to -128
    let res = runtime.invoke_contract(addr, "signed_add_div", vec![]);
    assert_eq!(i32::from_val(env, &res), -64);

    // 0 - 1 wraps to 255
    let res = runtime.invoke_contract(addr, "sub_shift", vec![]);
    assert_eq!(u32::from_val(env, &res), 15);

    // 16 * 17 = 272 wraps to 16
    let res = runtime.invoke_contract(addr, "mul_mod", vec![]);
    assert_eq!(u32::from_val(env, &res), 2);
}
