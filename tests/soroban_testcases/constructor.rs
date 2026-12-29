// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, compile_soroban, SorobanEnv};
use indexmap::Equivalent;
use soroban_sdk::{testutils::Address as _, Address, FromVal, IntoVal, String, Val};

#[test]
fn constructor_profile_test() {
    let mut runtime = SorobanEnv::new();

    let user = Address::generate(&runtime.env);
    let name = String::from_str(&runtime.env, "Alice");
    let age: Val = 30_u32.into_val(&runtime.env);

    let contract_src = r#"
        contract profile {
            address public user;
            string public name;
            uint32 public age;

            constructor(address _user, string memory _name, uint32 _age) {
                user = _user;
                name = _name;
                age = _age;
            }
        }
    "#;

    let addr = runtime.deploy_contract_with_args(contract_src, (user.clone(), name.clone(), age));

    let user_ret = runtime.invoke_contract(&addr, "user", vec![]);
    let name_ret = runtime.invoke_contract(&addr, "name", vec![]);
    let age_ret = runtime.invoke_contract(&addr, "age", vec![]);

    let expected_user = Address::from_val(&runtime.env, &user_ret);
    assert!(expected_user.equivalent(&user));

    let expected_name = String::from_val(&runtime.env, &name_ret);
    assert!(expected_name.equivalent(&name));

    let expected_age: u32 = FromVal::from_val(&runtime.env, &age_ret);
    assert_eq!(expected_age, 30);
}

#[test]
fn two_constructors_are_rejected() {
    let ns = compile_soroban(
        r#"
        contract Counter {
            constructor() {
            }

            constructor(uint32 initial) {
            }
        }
        "#,
    );

    assert!(ns.diagnostics.any_errors());
    assert!(ns
        .diagnostics
        .contains_message("constructor already defined"));
}

#[test]
fn function_name_containing_constructor_works() {
    let mut runtime = SorobanEnv::new();
    let src = r#"
        contract C {
            uint32 public persistent val;

            constructor(uint32 init) {
                val = init;
            }

            function my_constructor() public pure returns (uint32) {
                return 7;
            }

            function reset_constructor_val(uint32 v) public {
                val = v;
            }

            function get_val() public view returns (uint32) {
                return val;
            }
        }
    "#;

    let init: Val = 10_u32.into_val(&runtime.env);
    let addr = runtime.deploy_contract_with_args(src, (init,));

    let res = runtime.invoke_contract(&addr, "get_val", vec![]);
    assert_eq!(u32::from_val(&runtime.env, &res), 10);

    let res = runtime.invoke_contract(&addr, "my_constructor", vec![]);
    assert_eq!(u32::from_val(&runtime.env, &res), 7);

    let new_val = 42_u32.into_val(&runtime.env);
    runtime.invoke_contract(&addr, "reset_constructor_val", vec![new_val]);

    let res = runtime.invoke_contract(&addr, "get_val", vec![]);
    assert_eq!(u32::from_val(&runtime.env, &res), 42);
}

#[test]
fn contract_name_containing_constructor_works() {
    let src = r#"
        contract my_constructor_contract {
            uint32 public persistent x = 5;

            function get_double() public view returns (uint32) {
                return x * 2;
            }
        }
    "#;

    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, "get_double", vec![]);
    assert_eq!(u32::from_val(&runtime.env, &res), 10);
}

#[test]
fn function_with_modifier_named_constructor_works() {
    let src = r#"
        contract ModifiedFnCtor {
            uint32 public persistent x;

            modifier add_one() {
                _;
                x += 1;
            }

            function my_constructor(uint32 v) public add_one {
                x = v;
            }

            function get_x() public view returns (uint32) {
                return x;
            }
        }
    "#;

    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let v: Val = 10_u32.into_val(&runtime.env);
    runtime.invoke_contract(addr, "my_constructor", vec![v]);
    let res = runtime.invoke_contract(addr, "get_x", vec![]);
    assert_eq!(u32::from_val(&runtime.env, &res), 11);
}
