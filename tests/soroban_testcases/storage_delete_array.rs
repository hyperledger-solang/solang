// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, String as SString, U256};

// Regression test for https://github.com/hyperledger-solang/solang/issues/2149:
// reading `.length` of a storage array after `delete` used to fail with
// HostError(Value, InvalidInput) instead of returning 0.
#[test]
fn storage_array_length_after_delete() {
    let contract_src = r#"
        contract t4 {
            uint16[] items;
            function add() public { items.push(1); }
            function clear() public { delete items; }
            function len() public view returns (uint256) { return items.length; }
            function get(uint256 i) public view returns (uint16) { return items[i]; }
        }
    "#;

    let runtime = build_solidity(contract_src, |_| {});
    let addr = runtime.contracts.last().unwrap().clone();
    let len = |runtime: &crate::SorobanEnv| {
        let res = runtime.invoke_contract(&addr, "len", vec![]);
        U256::from_val(&runtime.env, &res)
    };

    // Freshly deployed: length is 0.
    assert_eq!(len(&runtime), U256::from_u128(&runtime.env, 0));

    runtime.invoke_contract(&addr, "add", vec![]);
    assert_eq!(len(&runtime), U256::from_u128(&runtime.env, 1));

    // After delete, length must be 0 again (this used to trap).
    runtime.invoke_contract(&addr, "clear", vec![]);
    assert_eq!(len(&runtime), U256::from_u128(&runtime.env, 0));

    // The array must be usable again after delete.
    runtime.invoke_contract(&addr, "add", vec![]);
    assert_eq!(len(&runtime), U256::from_u128(&runtime.env, 1));
    let res = runtime.invoke_contract(
        &addr,
        "get",
        vec![U256::from_u128(&runtime.env, 0).into_val(&runtime.env)],
    );
    assert_eq!(u32::from_val(&runtime.env, &res), 1);
}

// Deleting a whole state variable of any host-object type must reset it to
// its default value, not leave a missing ledger entry behind.
#[test]
fn storage_delete_whole_variable_other_types() {
    let contract_src = r#"
        contract t5 {
            struct Pair { uint64 a; uint64 b; }
            uint64 x;
            string s;
            bytes b;
            Pair p;
            function set_all() public {
                x = 42;
                s = "hello";
                b = hex"010203";
                p = Pair(7, 8);
            }
            function clear_all() public {
                delete x;
                delete s;
                delete b;
                delete p;
            }
            function get_x() public view returns (uint64) { return x; }
            function get_s() public view returns (string memory) { return s; }
            function get_b_len() public view returns (uint256) { return b.length; }
            function get_p() public view returns (uint64) { return p.a + p.b; }
        }
    "#;

    let runtime = build_solidity(contract_src, |_| {});
    let addr = runtime.contracts.last().unwrap().clone();

    runtime.invoke_contract(&addr, "set_all", vec![]);
    let res = runtime.invoke_contract(&addr, "get_x", vec![]);
    assert_eq!(u64::from_val(&runtime.env, &res), 42);

    runtime.invoke_contract(&addr, "clear_all", vec![]);

    let res = runtime.invoke_contract(&addr, "get_x", vec![]);
    assert_eq!(u64::from_val(&runtime.env, &res), 0);
    let res = runtime.invoke_contract(&addr, "get_s", vec![]);
    assert_eq!(
        SString::from_val(&runtime.env, &res),
        SString::from_str(&runtime.env, "")
    );
    let res = runtime.invoke_contract(&addr, "get_b_len", vec![]);
    assert_eq!(
        U256::from_val(&runtime.env, &res),
        U256::from_u128(&runtime.env, 0)
    );
    let res = runtime.invoke_contract(&addr, "get_p", vec![]);
    assert_eq!(u64::from_val(&runtime.env, &res), 0);
}
