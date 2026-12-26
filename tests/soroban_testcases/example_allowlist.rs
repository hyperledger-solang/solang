// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
use soroban_sdk::{testutils::Address as _, Address, FromVal, IntoVal};

const CONTRACT: &str = include_str!("../../examples/soroban/allowlist.sol");

fn deploy() -> (SorobanEnv, Address, Address) {
    let mut runtime = SorobanEnv::new();
    let admin = Address::generate(&runtime.env);
    let addr = runtime.deploy_contract_with_args(CONTRACT, (admin.clone(),));
    (runtime, addr, admin)
}

fn is_allowed(runtime: &SorobanEnv, addr: &Address, account: &Address) -> bool {
    FromVal::from_val(
        &runtime.env,
        &runtime.invoke_contract(
            addr,
            "is_allowed",
            vec![account.clone().into_val(&runtime.env)],
        ),
    )
}

fn member_count(runtime: &SorobanEnv, addr: &Address) -> u64 {
    FromVal::from_val(
        &runtime.env,
        &runtime.invoke_contract(addr, "member_count", vec![]),
    )
}

#[test]
fn example_allowlist_add_remove_and_check_in() {
    let (runtime, addr, admin) = deploy();
    let env = &runtime.env;
    runtime.env.mock_all_auths();

    // The constructor stored the admin, and the list starts empty.
    let stored_admin = Address::from_val(env, &runtime.invoke_contract(&addr, "admin", vec![]));
    assert_eq!(stored_admin, admin);

    let alice = Address::generate(env);
    let bob = Address::generate(env);
    assert!(!is_allowed(&runtime, &addr, &alice));
    assert_eq!(member_count(&runtime, &addr), 0);

    // The admin adds Alice; adding her twice does not double-count.
    runtime.invoke_contract(&addr, "add", vec![alice.clone().into_val(env)]);
    runtime.invoke_contract(&addr, "add", vec![alice.clone().into_val(env)]);
    assert!(is_allowed(&runtime, &addr, &alice));
    let allowed: bool = FromVal::from_val(
        env,
        &runtime.invoke_contract(&addr, "allowed", vec![alice.clone().into_val(env)]),
    );
    assert!(allowed);
    assert_eq!(member_count(&runtime, &addr), 1);

    // An allowlisted caller who authorizes the call can check in.
    let checked_in: bool = FromVal::from_val(
        env,
        &runtime.invoke_contract(&addr, "check_in", vec![alice.clone().into_val(env)]),
    );
    assert!(checked_in);

    // Bob is not on the list, so his check-in is rejected.
    let logs =
        runtime.invoke_contract_expect_error(&addr, "check_in", vec![bob.clone().into_val(env)]);
    assert!(
        logs.iter()
            .any(|log| log.contains("require condition failed")),
        "expected allowlist rejection, got logs: {logs:?}"
    );

    // Removing Alice revokes her access and updates the counter;
    // removing her again is a no-op.
    runtime.invoke_contract(&addr, "remove", vec![alice.clone().into_val(env)]);
    runtime.invoke_contract(&addr, "remove", vec![alice.clone().into_val(env)]);
    assert!(!is_allowed(&runtime, &addr, &alice));
    assert_eq!(member_count(&runtime, &addr), 0);
}

#[test]
fn example_allowlist_add_without_admin_authorization_fails() {
    // No mock_all_auths here: add() calls admin.requireAuth(), so a call
    // the admin has not authorized must fail.
    let (runtime, addr, _admin) = deploy();
    let alice = Address::generate(&runtime.env);

    let logs = runtime.invoke_contract_expect_error(
        &addr,
        "add",
        vec![alice.clone().into_val(&runtime.env)],
    );
    assert!(
        logs.iter().any(|log| log.contains("Auth")),
        "expected an authorization failure, got logs: {logs:?}"
    );
    assert!(!is_allowed(&runtime, &addr, &alice));
    assert_eq!(member_count(&runtime, &addr), 0);
}
