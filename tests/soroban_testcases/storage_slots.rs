// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{
    testutils::{storage::Persistent, Address as _},
    Address, FromVal, IntoVal, String as SorobanString, U256,
};

/// The storage slot is the key of the ledger entry. The slot number used to be passed to the host as
/// it is, and 15 is the first one which is not a valid `Val`, so any access to that slot trapped.
#[test]
fn more_than_fifteen_state_variables() {
    let vars: String = (0..80).map(|i| format!("uint64 v{i};\n")).collect();
    let set: String = (0..80).map(|i| format!("v{i} = {i} + 1;\n")).collect();
    let sum = (0..80).map(|i| format!("v{i}")).collect::<Vec<_>>();
    let src = format!(
        "contract C {{
            {vars}
            function set() public {{ {set} }}
            function sum() public view returns (uint64) {{ return {}; }}
            function last() public view returns (uint64) {{ return v79; }}
        }}",
        sum.join(" + ")
    );

    let runtime = build_solidity(&src, |_| {});
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "sum", vec![]);
    assert_eq!(u64::from_val(&runtime.env, &res), 0);

    runtime.invoke_contract(addr, "set", vec![]);

    // Every variable has its own entry
    let res = runtime.invoke_contract(addr, "sum", vec![]);
    assert_eq!(u64::from_val(&runtime.env, &res), 80 * 81 / 2);
    let res = runtime.invoke_contract(addr, "last", vec![]);
    assert_eq!(u64::from_val(&runtime.env, &res), 80);
}

/// Strings, arrays, structs and mappings are written in the constructor, so the contract could not
/// even be deployed. Fixed-length arrays and structs take more than one slot.
#[test]
fn composite_state_variables_in_high_slots() {
    let runtime = build_solidity(
        r#"
abstract contract A {
    uint64[3] a0;
    uint64[3] a1;
    uint64[3] a2;
    uint64[3] a3;
    uint64[3] a4;
}

contract C is A {
    struct S {
        uint32 x;
        uint64 y;
    }

    string persistent name = "high";
    uint64[3] instance fixed_arr;
    uint64[] persistent dynamic;
    S temporary s;
    mapping(address => uint64) persistent balances;
    bytes persistent data;

    function get_name() public view returns (string memory) {
        return name;
    }

    function arrays() public returns (uint64) {
        a4[2] = 100;
        fixed_arr[1] = 20;
        dynamic.push(1);
        dynamic.push(2);
        dynamic.pop();
        return a4[2] + fixed_arr[1] + dynamic[0] + uint64(dynamic.length);
    }

    function structs() public returns (uint64) {
        s.x = 5;
        s = S(s.x + 1, 7);
        delete s.x;
        return uint64(s.x) * 10 + s.y;
    }

    function balance(address who) public returns (uint64) {
        balances[who] += 3;
        return balances[who];
    }

    function bytes_len() public returns (uint32) {
        data.push(0x01);
        data.push(0x02);
        return uint32(data.length);
    }
}
        "#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "get_name", vec![]);
    assert_eq!(
        SorobanString::from_val(env, &res),
        SorobanString::from_str(env, "high")
    );
    let res = runtime.invoke_contract(addr, "arrays", vec![]);
    assert_eq!(u64::from_val(env, &res), 122);
    let res = runtime.invoke_contract(addr, "structs", vec![]);
    assert_eq!(u64::from_val(env, &res), 7);

    let user = Address::generate(env);
    for expected in [3u64, 6] {
        let res = runtime.invoke_contract(addr, "balance", vec![user.clone().into_val(env)]);
        assert_eq!(u64::from_val(env, &res), expected);
    }
    let res = runtime.invoke_contract(addr, "bytes_len", vec![]);
    assert_eq!(u32::from_val(env, &res), 2);
}

/// `extendTtl()` has to use the same key as the reads and writes of the variable.
#[test]
fn extend_ttl_in_high_slot() {
    let filler: String = (0..20)
        .map(|i| format!("uint64 instance v{i};\n"))
        .collect();
    let src = format!(
        "contract C {{
            {filler}
            uint64 persistent count = 11;
            function extend_ttl() public returns (int64) {{ return count.extendTtl(5000, 6000); }}
        }}"
    );
    let runtime = build_solidity(&src, |_| {});
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    runtime.invoke_contract(addr, "extend_ttl", vec![]);

    env.as_contract(addr, || {
        let persistent = env.storage().persistent();
        // `count` is the only persistent entry
        let key = persistent.all().keys().first().unwrap();
        assert_eq!(persistent.get_ttl(&key), 6000);
    });
}

/// Assembly sees the slot number, not the key of the ledger entry.
#[test]
fn slot_number_in_assembly() {
    let runtime = build_solidity(
        r#"
contract C {
    uint64[20] persistent a;
    uint64 persistent b;

    function slots() public pure returns (uint256 x, uint256 y) {
        assembly {
            x := a.slot
            y := b.slot
        }
    }
}
        "#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "slots", vec![]);
    let slots = <(U256, U256)>::from_val(env, &res);
    assert_eq!(slots, (U256::from_u32(env, 0), U256::from_u32(env, 20)));
}
