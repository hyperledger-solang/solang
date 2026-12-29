// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, compile_soroban, SorobanEnv};
use solang_parser::diagnostics::Level;
use soroban_sdk::{contracttype, Address, Bytes, IntoVal, String, TryFromVal, Val, U256};

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Inner {
    pub list: soroban_sdk::Vec<u64>,
    pub name: String,
}

/// Call an accessor function and convert the values it returns.
fn get<T: TryFromVal<soroban_sdk::Env, Val>>(
    runtime: &SorobanEnv,
    function: &str,
    args: Vec<Val>,
) -> T {
    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, function, args);

    T::try_from_val(&runtime.env, &res)
        .unwrap_or_else(|_| panic!("unexpected values from {function}()"))
}

fn index(runtime: &SorobanEnv, value: u32) -> Val {
    U256::from_u32(&runtime.env, value).into_val(&runtime.env)
}

fn errors(src: &str) -> Vec<std::string::String> {
    compile_soroban(src)
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .map(|diagnostic| diagnostic.message.clone())
        .collect()
}

type Members = (u64, bool, String, Bytes);

fn members(runtime: &SorobanEnv, a: u64, b: bool, s: &str, d: &[u8]) -> Members {
    let env = &runtime.env;

    (a, b, String::from_str(env, s), Bytes::from_slice(env, d))
}

#[test]
fn variable_array_and_mapping() {
    let runtime = build_solidity(
        r#"contract test {
            struct S { uint64 a; bool b; string s; bytes d; }

            S public single = S(1, true, "one", hex"01");
            S[] public list;
            mapping(uint64 => S) public map;
            mapping(uint64 => mapping(bool => S)) public nested_map;

            function set() public {
                single.a = 10;
                list.push(S(2, false, "two", hex"02"));
                list.push(S(3, true, "three", hex"0303"));
                map[7] = S(5, true, "five", hex"05");
                nested_map[8][true].a = 6;
                nested_map[8][true].s = "six";
            }
        }"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();
    let get = |function: &str, args: Vec<Val>| get::<Members>(&runtime, function, args);
    let members = |a: u64, b: bool, s: &str, d: &[u8]| members(&runtime, a, b, s, d);
    let key = |key: u64| -> Val { key.into_val(env) };
    let unset = members(0, false, "", &[]);

    assert_eq!(get("single", vec![]), members(1, true, "one", &[1]));
    assert_eq!(get("map", vec![key(7)]), unset);

    runtime.invoke_contract(addr, "set", vec![]);

    assert_eq!(get("single", vec![]), members(10, true, "one", &[1]));
    assert_eq!(
        get("list", vec![index(&runtime, 1)]),
        members(3, true, "three", &[3, 3])
    );
    assert_eq!(get("map", vec![key(7)]), members(5, true, "five", &[5]));
    assert_eq!(get("map", vec![key(8)]), unset);
    assert_eq!(
        get("nested_map", vec![key(8), true.into_val(env)]),
        members(6, false, "six", &[])
    );
    assert_eq!(get("nested_map", vec![key(8), false.into_val(env)]), unset);

    // the index is checked
    runtime.invoke_contract_expect_error(addr, "list", vec![index(&runtime, 2)]);
}

#[test]
fn nested_arrays_and_mappings() {
    let runtime = build_solidity(
        r#"contract test {
            struct S { uint64 a; bool b; string s; bytes d; }

            S[2][] public nested_list;
            S[2] public fixed_list;
            mapping(uint64 => S[]) public map_of_lists;
            mapping(uint64 => S)[2] public list_of_maps;

            constructor() {
                nested_list.push();
                nested_list.push();
                nested_list[1][0].a = 7;
                fixed_list[1] = S(4, true, "four", hex"04");
                map_of_lists[9].push(S(8, false, "eight", hex"08"));
                list_of_maps[1][3] = S(9, true, "nine", hex"09");
            }
        }"#,
        |_| {},
    );
    let env = &runtime.env;
    let get = |function: &str, args: Vec<Val>| get::<Members>(&runtime, function, args);
    let members = |a: u64, b: bool, s: &str, d: &[u8]| members(&runtime, a, b, s, d);
    let index = |value: u32| index(&runtime, value);
    let unset = members(0, false, "", &[]);

    assert_eq!(
        get("nested_list", vec![index(1), index(0)]),
        members(7, false, "", &[])
    );
    assert_eq!(get("nested_list", vec![index(0), index(1)]), unset);
    assert_eq!(
        get("fixed_list", vec![index(1)]),
        members(4, true, "four", &[4])
    );
    assert_eq!(get("fixed_list", vec![index(0)]), unset);
    assert_eq!(
        get("map_of_lists", vec![9_u64.into_val(env), index(0)]),
        members(8, false, "eight", &[8])
    );
    assert_eq!(
        get("list_of_maps", vec![index(1), 3_u64.into_val(env)]),
        members(9, true, "nine", &[9])
    );
    assert_eq!(
        get("list_of_maps", vec![index(0), 3_u64.into_val(env)]),
        unset
    );
}

#[test]
fn arrays_and_mappings_are_omitted() {
    let runtime = build_solidity(
        r#"contract test {
            struct Inner { string name; uint64[] list; }
            struct S {
                uint64[] before;
                uint64 a;
                mapping(uint64 => uint64) map;
                Inner inner;
                uint64[2] fixed_list;
                int128 b;
                string[] last;
            }
            struct One { mapping(uint64 => uint64) map; uint64 a; bytes[] list; }

            mapping(uint64 => S) public many;
            One[1] public one;

            constructor() {
                many[1].before.push(1);
                many[1].a = 2;
                many[1].map[3] = 3;
                many[1].inner.name = "four";
                many[1].inner.list.push(5);
                many[1].fixed_list[1] = 6;
                many[1].b = -7;
                many[1].last.push("eight");
                one[0].map[1] = 9;
                one[0].a = 10;
            }
        }"#,
        |_| {},
    );
    let env = &runtime.env;

    // a struct in the struct is returned as a struct, with its arrays
    assert_eq!(
        get::<(u64, Inner, i128)>(&runtime, "many", vec![1_u64.into_val(env)]),
        (
            2,
            Inner {
                list: soroban_sdk::vec![env, 5],
                name: String::from_str(env, "four"),
            },
            -7
        )
    );
    // a single value is not returned as a Vec
    assert_eq!(get::<u64>(&runtime, "one", vec![index(&runtime, 0)]), 10);
}

#[test]
fn storage_types_and_constants() {
    let runtime = build_solidity(
        r#"contract test {
            struct S { uint64 a; string s; uint64[2] list; }

            S public constant constant_value = S(1, "one", [uint64(1), 2]);
            S public instance instance_value;
            mapping(uint64 => S) public temporary temporary_map;

            constructor() {
                instance_value = S(2, "two", [uint64(1), 2]);
                temporary_map[1] = S(3, "three", [uint64(1), 2]);
            }
        }"#,
        |_| {},
    );
    let env = &runtime.env;
    let get = |function: &str, args: Vec<Val>| get::<(u64, String)>(&runtime, function, args);

    assert_eq!(
        get("constant_value", vec![]),
        (1, String::from_str(env, "one"))
    );
    assert_eq!(
        get("instance_value", vec![]),
        (2, String::from_str(env, "two"))
    );
    assert_eq!(
        get("temporary_map", vec![1_u64.into_val(env)]),
        (3, String::from_str(env, "three"))
    );
}

#[test]
fn override_and_call_from_other_contract() {
    let mut runtime = build_solidity(
        r#"
        interface Shop {
            function items(uint64 id) external returns (address owner, int128 price, string memory name);
        }

        contract Store is Shop {
            struct Item { address owner; int128 price; string name; uint64[] history; }

            mapping(uint64 => Item) public override items;

            constructor() {
                items[3].owner = address(this);
                items[3].price = 250;
                items[3].name = "lamp";
            }
        }"#,
        |_| {},
    );
    runtime.deploy_contract(
        r#"
        interface Shop {
            function items(uint64 id) external returns (address owner, int128 price, string memory name);
        }

        contract Buyer {
            function check(address shop) public returns (bool, int128, string memory) {
                (address owner, int128 price, string memory name) = Shop(shop).items(3);
                return (owner == shop, price, name);
            }
        }"#,
    );
    let shop: Address = runtime.contracts[0].clone();

    assert_eq!(
        get::<(bool, i128, String)>(&runtime, "check", vec![shop.into_val(&runtime.env)]),
        (true, 250, String::from_str(&runtime.env, "lamp"))
    );
}

#[test]
fn unsupported_getters_are_rejected() {
    assert_eq!(
        errors(
            r#"contract test {
                struct S { uint64[] a; mapping(uint64 => uint64) b; }
                S public s;
            }"#
        ),
        ["accessor function cannot return any values, since all members of 'struct test.S' are mappings or arrays"]
    );
    assert_eq!(
        errors(
            r#"contract test {
                struct Inner { mapping(uint64 => uint64) a; }
                struct S { uint64 a; Inner b; }
                S[] public s;
            }"#
        ),
        ["mapping in a struct variable cannot be public"]
    );
    assert_eq!(
        errors(
            r#"contract test {
                struct Inner { function() external f; }
                struct S { uint64 a; Inner b; }
                S public s;
            }"#
        ),
        ["type 'function() external' is not supported as a Soroban public variable accessor return value"]
    );
    assert_eq!(
        errors(
            r#"
            interface I { function f() external; }
            contract test {
                struct S { uint64 a; I b; }
                S public s;
            }"#
        ),
        ["type 'contract I' is not supported as a Soroban public variable accessor return value"]
    );

    // the arrays are not counted
    let many = |members: usize| {
        let members: std::string::String =
            (0..members).map(|no| format!("uint32 m{no}; ")).collect();

        format!("contract test {{ struct S {{ uint64[] a; {members} }} S public s; }}")
    };
    assert_eq!(errors(&many(12)), Vec::<std::string::String>::new());
    assert_eq!(
        errors(&many(13)),
        ["accessor function would return 13 values, but a Soroban function can return at most 12"]
    );
}
