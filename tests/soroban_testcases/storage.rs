// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, Val};

#[test]
fn counter() {
    let src = build_solidity(
        r#"contract counter {
            uint64 public count = 10;
        
            function increment() public returns (uint64){
                count += 1;
                return count;
            }
        
            function decrement() public returns (uint64){
                count -= 1;
                return count;
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();

    let res = src.invoke_contract(addr, "count", vec![]);
    let expected: Val = 10_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    src.invoke_contract(addr, "increment", vec![]);
    let res = src.invoke_contract(addr, "count", vec![]);
    let expected: Val = 11_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    src.invoke_contract(addr, "decrement", vec![]);
    let res = src.invoke_contract(addr, "count", vec![]);
    let expected: Val = 10_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));
}

#[test]
fn different_storage_types() {
    let src = build_solidity(
        r#"contract sesa {
            
    uint64 public temporary sesa = 1;
    uint64 public instance sesa1 = 1;
    uint64 public persistent sesa2 = 2;
    uint64 public sesa3 = 2;

    function inc() public {
        sesa++;
        sesa1++;
        sesa2++;
        sesa3++;
    }

    function dec() public {
        sesa--;
        sesa1--;
        sesa2--;
        sesa3--;
    }
}"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();

    let res = src.invoke_contract(addr, "sesa", vec![]);
    let expected: Val = 1_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    let res = src.invoke_contract(addr, "sesa1", vec![]);
    let expected: Val = 1_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    let res = src.invoke_contract(addr, "sesa2", vec![]);
    let expected: Val = 2_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    let res = src.invoke_contract(addr, "sesa3", vec![]);
    let expected: Val = 2_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    src.invoke_contract(addr, "inc", vec![]);
    let res = src.invoke_contract(addr, "sesa", vec![]);
    let expected: Val = 2_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    let res = src.invoke_contract(addr, "sesa1", vec![]);
    let expected: Val = 2_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    let res = src.invoke_contract(addr, "sesa2", vec![]);
    let expected: Val = 3_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    let res = src.invoke_contract(addr, "sesa3", vec![]);
    let expected: Val = 3_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    src.invoke_contract(addr, "dec", vec![]);
    let res = src.invoke_contract(addr, "sesa", vec![]);
    let expected: Val = 1_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    let res = src.invoke_contract(addr, "sesa1", vec![]);
    let expected: Val = 1_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    let res = src.invoke_contract(addr, "sesa2", vec![]);
    let expected: Val = 2_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    let res = src.invoke_contract(addr, "sesa3", vec![]);
    let expected: Val = 2_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    let diags = src.compiler_diagnostics;

    assert!(diags
        .contains_message("storage type not specified for `sesa3`, defaulting to `persistent`"));
}

/// The variables of a contract and its bases can be used with the name of the contract in front,
/// for example if a parameter has the same name
#[test]
fn state_variable_with_contract_name() {
    let src = build_solidity(
        r#"abstract contract Limits {
            struct Range {
                uint32 low;
                uint32 high;
            }

            uint32 internal limit = 3;
            uint32[] internal history;
            mapping(uint32 => uint32) internal used;
            Range internal range;
            uint32 immutable step;

            constructor(uint32 step) {
                Limits.step = step;
            }

            modifier below(uint32 value) {
                require(value < Limits.limit);
                _;
            }

            function set_limit(uint32 limit) public {
                Limits.history.push(Limits.limit);
                Limits.limit = limit;
            }
        }

        contract Counter is Limits {
            uint32 internal count = Limits.limit * 2;

            constructor() Limits(5) {}

            function add(uint32 count) public below(count) returns (uint32) {
                Counter.count += count * Limits.step;
                Limits.used[count]++;
                return Counter.count;
            }

            function values() public returns (uint32, uint32, uint32, uint32) {
                Limits.range = Range(1, 2);
                Limits.range.high = 8;
                Range memory range = Limits.range;
                range.low = 7;

                delete Limits.history[0];
                Limits.history.push(4);

                return (
                    Limits.range.low * 10 + range.high,
                    Limits.history[0] * 10 + Limits.history[1],
                    uint32(Limits.history.length),
                    Limits.used[2]
                );
            }
        }"#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();
    let env = &src.env;

    // the count starts with 3 * 2
    let res = src.invoke_contract(addr, "add", vec![2_u32.into_val(env)]);
    assert_eq!(u32::from_val(env, &res), 16);

    // 4 is not below the limit yet
    src.invoke_contract_expect_error(addr, "add", vec![4_u32.into_val(env)]);

    src.invoke_contract(addr, "set_limit", vec![5_u32.into_val(env)]);

    let res = src.invoke_contract(addr, "add", vec![4_u32.into_val(env)]);
    assert_eq!(u32::from_val(env, &res), 36);

    let res = src.invoke_contract(addr, "values", vec![]);
    assert_eq!(<(u32, u32, u32, u32)>::from_val(env, &res), (18, 4, 2, 1));
}
