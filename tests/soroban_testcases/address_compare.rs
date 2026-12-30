// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, SorobanEnv};
use soroban_sdk::{testutils::Address as _, Address, FromVal, IntoVal};

const SETTER_SRC: &str = r#"contract addr_cmp {
    address instance admin;

    function set_admin(address a) public {
        admin = a;
    }

    function is_admin(address who) public view returns (bool) {
        return admin == who;
    }

    function not_admin(address who) public view returns (bool) {
        return admin != who;
    }

    function same(address a, address b) public pure returns (bool) {
        return a == b;
    }
}"#;

#[test]
fn address_equal_storage_vs_arg() {
    let runtime = build_solidity(SETTER_SRC, |_| {});
    let admin = Address::generate(&runtime.env);
    let other = Address::generate(&runtime.env);
    let addr = runtime.contracts.first().unwrap().clone();

    runtime.invoke_contract(
        &addr,
        "set_admin",
        vec![admin.clone().into_val(&runtime.env)],
    );

    let res = runtime.invoke_contract(
        &addr,
        "is_admin",
        vec![admin.clone().into_val(&runtime.env)],
    );
    assert!(bool::from_val(&runtime.env, &res));

    let res = runtime.invoke_contract(
        &addr,
        "is_admin",
        vec![other.clone().into_val(&runtime.env)],
    );
    assert!(!bool::from_val(&runtime.env, &res));
}

#[test]
fn address_not_equal_storage_vs_arg() {
    let runtime = build_solidity(SETTER_SRC, |_| {});
    let admin = Address::generate(&runtime.env);
    let other = Address::generate(&runtime.env);
    let addr = runtime.contracts.first().unwrap().clone();

    runtime.invoke_contract(
        &addr,
        "set_admin",
        vec![admin.clone().into_val(&runtime.env)],
    );

    let res = runtime.invoke_contract(
        &addr,
        "not_admin",
        vec![admin.clone().into_val(&runtime.env)],
    );
    assert!(!bool::from_val(&runtime.env, &res));

    let res = runtime.invoke_contract(
        &addr,
        "not_admin",
        vec![other.clone().into_val(&runtime.env)],
    );
    assert!(bool::from_val(&runtime.env, &res));
}

#[test]
fn address_equal_arg_vs_arg() {
    let runtime = build_solidity(SETTER_SRC, |_| {});
    let a = Address::generate(&runtime.env);
    let b = Address::generate(&runtime.env);
    let addr = runtime.contracts.first().unwrap().clone();

    let res = runtime.invoke_contract(
        &addr,
        "same",
        vec![
            a.clone().into_val(&runtime.env),
            a.clone().into_val(&runtime.env),
        ],
    );
    assert!(bool::from_val(&runtime.env, &res));

    let res = runtime.invoke_contract(
        &addr,
        "same",
        vec![
            a.clone().into_val(&runtime.env),
            b.clone().into_val(&runtime.env),
        ],
    );
    assert!(!bool::from_val(&runtime.env, &res));
}

#[test]
fn address_ordering() {
    let runtime = build_solidity(
        r#"contract C {
            function lt(address a, address b) public pure returns (bool) { return a < b; }
            function le(address a, address b) public pure returns (bool) { return a <= b; }
            function gt(address a, address b) public pure returns (bool) { return a > b; }
            function ge(address a, address b) public pure returns (bool) { return a >= b; }
        }"#,
        |_| {},
    );
    let env = &runtime.env;
    let a = Address::generate(env);
    let b = Address::generate(env);

    for (left, right) in [(&a, &b), (&b, &a), (&a, &a)] {
        for (op, expected) in [
            ("lt", left < right),
            ("le", left <= right),
            ("gt", left > right),
            ("ge", left >= right),
        ] {
            let result = runtime.invoke_contract(
                &runtime.contracts[0],
                op,
                vec![left.into_val(env), right.into_val(env)],
            );
            assert_eq!(
                bool::from_val(env, &result),
                expected,
                "{left:?} {op} {right:?}"
            );
        }
    }
}

const CONSTRUCTOR_SRC: &str = r#"contract addr_cmp_ctor {
    address instance admin;

    constructor(address admin_) {
        admin = admin_;
    }

    function is_admin(address who) public view returns (bool) {
        return admin == who;
    }
}"#;

#[test]
fn address_equal_constructor_stored() {
    let mut runtime = SorobanEnv::new();
    let admin = Address::generate(&runtime.env);
    let other = Address::generate(&runtime.env);

    let addr = runtime.deploy_contract_with_args(CONSTRUCTOR_SRC, (admin.clone(),));

    let res = runtime.invoke_contract(
        &addr,
        "is_admin",
        vec![admin.clone().into_val(&runtime.env)],
    );
    assert!(bool::from_val(&runtime.env, &res));

    let res = runtime.invoke_contract(
        &addr,
        "is_admin",
        vec![other.clone().into_val(&runtime.env)],
    );
    assert!(!bool::from_val(&runtime.env, &res));
}

const REGISTRY_SRC: &str = r#"contract registry {
    struct Item {
        address owner;
        uint64 price;
    }

    mapping(uint64 => address) owners;
    mapping(uint64 => Item) items;
    address[] members;
    address last;

    function put(uint64 id, address who) public {
        owners[id] = who;
        items[id] = Item(who, 10);
        members.push(who);
    }

    function mapping_eq(address who) public view returns (bool) {
        return owners[1] == who;
    }

    function mapping_eq_reversed(address who) public view returns (bool) {
        return who == owners[1];
    }

    function mapping_ne(address who) public view returns (bool) {
        return !(owners[1] != who);
    }

    function struct_eq(address who) public view returns (bool) {
        return items[1].owner == who;
    }

    function array_eq(address who) public view returns (bool) {
        return members[0] == who;
    }

    function same_owner(uint64 a, uint64 b) public view returns (bool) {
        return owners[a] == owners[b];
    }

    function copy_to_variable() public returns (address) {
        last = owners[1];
        return last;
    }

    function copy_to_mapping() public returns (address) {
        owners[7] = owners[1];
        return owners[7];
    }

    function copy_to_array() public returns (address) {
        members.push(owners[1]);
        return members[members.length - 1];
    }
}"#;

#[test]
fn address_equal_mapping_struct_array_vs_arg() {
    let runtime = build_solidity(REGISTRY_SRC, |_| {});
    let env = &runtime.env;
    let owner = Address::generate(env);
    let other = Address::generate(env);
    let addr = runtime.contracts.first().unwrap();

    runtime.invoke_contract(
        addr,
        "put",
        vec![1_u64.into_val(env), owner.clone().into_val(env)],
    );

    for name in [
        "mapping_eq",
        "mapping_eq_reversed",
        "mapping_ne",
        "struct_eq",
        "array_eq",
    ] {
        for (who, expected) in [(&owner, true), (&other, false)] {
            let res = runtime.invoke_contract(addr, name, vec![who.clone().into_val(env)]);
            assert_eq!(bool::from_val(env, &res), expected, "{name}");
        }
    }

    for (id, who) in [(2_u64, &owner), (3, &other)] {
        runtime.invoke_contract(
            addr,
            "put",
            vec![id.into_val(env), who.clone().into_val(env)],
        );
    }
    for (id, expected) in [(2_u64, true), (3, false)] {
        let res = runtime.invoke_contract(
            addr,
            "same_owner",
            vec![1_u64.into_val(env), id.into_val(env)],
        );
        assert_eq!(bool::from_val(env, &res), expected);
    }
}

#[test]
fn address_copied_from_mapping() {
    let runtime = build_solidity(REGISTRY_SRC, |_| {});
    let env = &runtime.env;
    let owner = Address::generate(env);
    let addr = runtime.contracts.first().unwrap();

    runtime.invoke_contract(
        addr,
        "put",
        vec![1_u64.into_val(env), owner.clone().into_val(env)],
    );

    for name in ["copy_to_variable", "copy_to_mapping", "copy_to_array"] {
        let res = runtime.invoke_contract(addr, name, vec![]);
        assert_eq!(Address::from_val(env, &res), owner, "{name}");
    }
}

#[test]
fn address_equal_external_call_vs_arg() {
    let mut runtime = SorobanEnv::new();
    let admin = Address::generate(&runtime.env);
    let other = Address::generate(&runtime.env);

    let token = runtime.deploy_contract_with_args(
        r#"contract token {
            address public admin;
            constructor(address admin_) {
                admin = admin_;
            }
            function get_admin() public view returns (address) {
                return admin;
            }
        }"#,
        (admin.clone(),),
    );
    let vault = runtime.deploy_contract(
        r#"interface IToken {
            function get_admin() external returns (address);
        }
        contract vault {
            function is_admin(address token, address who) public returns (bool) {
                return IToken(token).get_admin() == who;
            }
        }"#,
    );

    for (who, expected) in [(&admin, true), (&other, false)] {
        let res = runtime.invoke_contract(
            &vault,
            "is_admin",
            vec![
                token.clone().into_val(&runtime.env),
                who.clone().into_val(&runtime.env),
            ],
        );
        assert_eq!(bool::from_val(&runtime.env, &res), expected);
    }
}
