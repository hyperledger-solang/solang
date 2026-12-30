// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, U256};

/// The strength reduce pass took the result of these comparisons for known, and did not look at
/// the assignment in the other branch. The multiply was then done with 64 bits.
#[test]
fn multiply_after_branch_on_unknown_value() {
    let runtime = build_solidity(
        r#"contract math {
    uint256 constant BIG = 1 << 100;

    function eq(uint256 x, uint32 z) public returns (uint256) {
        uint256 y = 1;
        if (x == 5) {
            y = BIG;
        }
        return y * z;
    }

    function ne(uint256 x, uint32 z) public returns (uint256) {
        uint256 y = BIG;
        if (x != 5) {
            y = 1;
        }
        return y * z;
    }

    function gt(uint256 x, uint32 z) public returns (uint256) {
        uint256 y = BIG;
        if (x > 5) {
            y = 1;
        }
        return y * z;
    }

    function ge(uint256 x, uint32 z) public returns (uint256) {
        uint256 y = BIG;
        if (x >= 5) {
            y = 1;
        }
        return y * z;
    }

    function lt(uint256 x, uint32 z) public returns (uint256) {
        uint256 y = BIG;
        if (x < 5) {
            y = 1;
        }
        return y * z;
    }

    function le(uint256 x, uint32 z) public returns (uint256) {
        uint256 y = BIG;
        if (x <= 5) {
            y = 1;
        }
        return y * z;
    }
}"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();
    let big = 1u128 << 100;

    for x in [0u128, 4, 5, 6, 1 << 90] {
        for (name, is_big) in [
            ("eq", x == 5),
            ("ne", x == 5),
            ("gt", x <= 5),
            ("ge", x < 5),
            ("lt", x >= 5),
            ("le", x > 5),
        ] {
            let res = runtime.invoke_contract(
                addr,
                name,
                vec![U256::from_u128(env, x).into_val(env), 3u32.into_val(env)],
            );
            assert_eq!(
                U256::from_val(env, &res),
                U256::from_u128(env, if is_big { 3 * big } else { 3 }),
                "{name} {x}"
            );
        }
    }
}
