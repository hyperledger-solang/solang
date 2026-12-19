// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, FromVal, IntoVal, String as SString};

const CONTRACT: &str = r#"
contract registry {
    mapping(string => address) public temporary owners;
    mapping(string => bool) public temporary registered;

    event Registered(address indexed owner, string name);
    event Updated(address indexed owner, string name);
    event Removed(address indexed owner, string name);

    function register(string memory name, address owner) public {
        owner.requireAuth();
        require(!registered[name], "name taken");
        owners[name] = owner;
        registered[name] = true;
        emit Registered(owner, name);
    }

    function resolve(string memory name) public view returns (address) {
        require(registered[name], "not registered");
        return owners[name];
    }

    function update(string memory name, address new_owner) public {
        require(registered[name], "not registered");
        owners[name].requireAuth();
        owners[name] = new_owner;
        emit Updated(new_owner, name);
    }

    function remove(string memory name) public {
        require(registered[name], "not registered");
        address owner = owners[name];
        owner.requireAuth();
        delete owners[name];
        delete registered[name];
        emit Removed(owner, name);
    }
}
"#;

#[test]
fn example_registry_register_resolve_update_remove() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    runtime.env.mock_all_auths();

    let owner = Address::generate(env);
    let new_owner = Address::generate(env);
    let name = SString::from_str(env, "alice");

    runtime.invoke_contract(
        addr,
        "register",
        vec![name.clone().into_val(env), owner.clone().into_val(env)],
    );

    let resolved: Address = FromVal::from_val(
        env,
        &runtime.invoke_contract(addr, "resolve", vec![name.clone().into_val(env)]),
    );
    assert_eq!(resolved, owner);

    runtime.invoke_contract(
        addr,
        "update",
        vec![name.clone().into_val(env), new_owner.clone().into_val(env)],
    );

    let resolved: Address = FromVal::from_val(
        env,
        &runtime.invoke_contract(addr, "resolve", vec![name.clone().into_val(env)]),
    );
    assert_eq!(resolved, new_owner);

    runtime.invoke_contract(addr, "remove", vec![name.clone().into_val(env)]);

    let is_registered: bool = FromVal::from_val(
        env,
        &runtime.invoke_contract(addr, "registered", vec![name.into_val(env)]),
    );
    assert!(!is_registered);
}

#[test]
#[should_panic]
fn example_registry_update_without_owner_auth_fails() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    runtime.env.mock_all_auths();

    let owner = Address::generate(env);
    let other = Address::generate(env);
    let name = SString::from_str(env, "alice");

    runtime.invoke_contract(
        addr,
        "register",
        vec![name.clone().into_val(env), owner.into_val(env)],
    );

    // No authorizations are provided for this call, so the owner's
    // requireAuth() check in update() must reject it.
    runtime.env.set_auths(&[]);
    runtime.invoke_contract(
        addr,
        "update",
        vec![name.into_val(env), other.into_val(env)],
    );
}

#[test]
#[should_panic]
fn example_registry_register_taken_name_fails() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    runtime.env.mock_all_auths();

    let owner = Address::generate(env);
    let other = Address::generate(env);
    let name = SString::from_str(env, "alice");

    runtime.invoke_contract(
        addr,
        "register",
        vec![name.clone().into_val(env), owner.into_val(env)],
    );
    runtime.invoke_contract(
        addr,
        "register",
        vec![name.into_val(env), other.into_val(env)],
    );
}

#[test]
#[should_panic]
fn example_registry_resolve_unknown_name_fails() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let name = SString::from_str(env, "nobody");
    runtime.invoke_contract(addr, "resolve", vec![name.into_val(env)]);
}
