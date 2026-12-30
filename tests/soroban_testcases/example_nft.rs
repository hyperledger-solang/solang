// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
use soroban_sdk::{
    testutils::{Address as _, AuthorizedFunction},
    Address, FromVal, IntoVal, String, Symbol, Val,
};

const CONTRACT: &str = include_str!("../../examples/soroban/nft.sol");

fn deploy(runtime: &mut SorobanEnv, admin: &Address) -> Address {
    let env = runtime.env.clone();
    runtime.deploy_contract_with_args(
        CONTRACT,
        (
            admin.clone(),
            String::from_str(&env, "Kittens"),
            String::from_str(&env, "KIT"),
        ),
    )
}

/// Call `function` and return whether it failed.
fn fails(runtime: &SorobanEnv, addr: &Address, function: &str, args: Vec<Val>) -> bool {
    let env = &runtime.env;
    let mut args_soroban = soroban_sdk::vec![env];
    for arg in args {
        args_soroban.push_back(arg);
    }
    env.try_invoke_contract::<Val, soroban_sdk::Error>(
        addr,
        &Symbol::new(env, function),
        args_soroban,
    )
    .is_err()
}

fn owner_of(runtime: &SorobanEnv, addr: &Address, id: u64) -> Address {
    let env = &runtime.env;
    Address::from_val(
        env,
        &runtime.invoke_contract(addr, "ownerOf", vec![id.into_val(env)]),
    )
}

fn balance_of(runtime: &SorobanEnv, addr: &Address, owner: &Address) -> u64 {
    let env = &runtime.env;
    u64::from_val(
        env,
        &runtime.invoke_contract(addr, "balanceOf", vec![owner.into_val(env)]),
    )
}

#[test]
fn example_nft_mint_and_transfer() {
    let mut runtime = SorobanEnv::new();
    let env = runtime.env.clone();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let addr = deploy(&mut runtime, &admin);

    let name = runtime.invoke_contract(&addr, "name", vec![]);
    assert_eq!(
        String::from_val(&env, &name),
        String::from_str(&env, "Kittens")
    );
    let symbol = runtime.invoke_contract(&addr, "symbol", vec![]);
    assert_eq!(
        String::from_val(&env, &symbol),
        String::from_str(&env, "KIT")
    );

    runtime.invoke_contract(
        &addr,
        "mint",
        vec![alice.into_val(&env), 1_u64.into_val(&env)],
    );
    runtime.invoke_contract(
        &addr,
        "mint",
        vec![alice.into_val(&env), 2_u64.into_val(&env)],
    );

    // minting needs the admin's signature
    assert_eq!(env.auths()[0].0, admin);

    assert_eq!(owner_of(&runtime, &addr, 1), alice);
    assert_eq!(owner_of(&runtime, &addr, 2), alice);
    assert_eq!(balance_of(&runtime, &addr, &alice), 2);
    assert_eq!(balance_of(&runtime, &addr, &bob), 0);

    runtime.invoke_contract(
        &addr,
        "transfer",
        vec![
            alice.into_val(&env),
            bob.into_val(&env),
            1_u64.into_val(&env),
        ],
    );

    // the transfer was authorized by alice, the current owner
    let auths = env.auths();
    assert_eq!(auths.len(), 1);
    assert_eq!(auths[0].0, alice);
    assert!(matches!(
        &auths[0].1.function,
        AuthorizedFunction::Contract((contract, function, _))
            if *contract == addr && *function == Symbol::new(&env, "transfer")
    ));

    assert_eq!(owner_of(&runtime, &addr, 1), bob);
    assert_eq!(owner_of(&runtime, &addr, 2), alice);
    assert_eq!(balance_of(&runtime, &addr, &alice), 1);
    assert_eq!(balance_of(&runtime, &addr, &bob), 1);

    let exists = runtime.invoke_contract(&addr, "exists", vec![3_u64.into_val(&env)]);
    assert!(!bool::from_val(&env, &exists));
}

#[test]
fn example_nft_only_the_owner_can_transfer() {
    let mut runtime = SorobanEnv::new();
    let env = runtime.env.clone();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let addr = deploy(&mut runtime, &admin);

    runtime.invoke_contract(
        &addr,
        "mint",
        vec![alice.into_val(&env), 7_u64.into_val(&env)],
    );

    // bob signs, but he does not own token 7
    assert!(fails(
        &runtime,
        &addr,
        "transfer",
        vec![bob.into_val(&env), bob.into_val(&env), 7_u64.into_val(&env)],
    ));

    // a token that was never minted
    assert!(fails(
        &runtime,
        &addr,
        "transfer",
        vec![
            alice.into_val(&env),
            bob.into_val(&env),
            8_u64.into_val(&env)
        ],
    ));
    assert!(fails(
        &runtime,
        &addr,
        "ownerOf",
        vec![8_u64.into_val(&env)]
    ));

    // the same id cannot be minted twice
    assert!(fails(
        &runtime,
        &addr,
        "mint",
        vec![bob.into_val(&env), 7_u64.into_val(&env)],
    ));

    assert_eq!(owner_of(&runtime, &addr, 7), alice);
    assert_eq!(balance_of(&runtime, &addr, &alice), 1);
    assert_eq!(balance_of(&runtime, &addr, &bob), 0);
}

#[test]
fn example_nft_calls_without_a_signature_fail() {
    let mut runtime = SorobanEnv::new();
    let env = runtime.env.clone();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let alice = Address::generate(&env);
    let bob = Address::generate(&env);
    let addr = deploy(&mut runtime, &admin);

    runtime.invoke_contract(
        &addr,
        "mint",
        vec![alice.into_val(&env), 1_u64.into_val(&env)],
    );

    // from now on nobody has signed anything
    env.set_auths(&[]);

    assert!(fails(
        &runtime,
        &addr,
        "transfer",
        vec![
            alice.into_val(&env),
            bob.into_val(&env),
            1_u64.into_val(&env)
        ],
    ));
    assert!(fails(
        &runtime,
        &addr,
        "mint",
        vec![bob.into_val(&env), 2_u64.into_val(&env)],
    ));

    assert_eq!(owner_of(&runtime, &addr, 1), alice);
    assert_eq!(balance_of(&runtime, &addr, &bob), 0);
}
