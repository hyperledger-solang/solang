// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
use soroban_sdk::{
    testutils::{storage::Instance as _, Address as _, AuthorizedFunction, Ledger},
    Address, FromVal, IntoVal, String, Symbol, Val,
};

const FAUCET: &str = include_str!("../../examples/soroban/faucet.sol");
const TOKEN: &str = include_str!("../../examples/soroban/token.sol");

const AMOUNT: i128 = 10;
const COOLDOWN: u64 = 100;

struct Setup {
    runtime: SorobanEnv,
    admin: Address,
    token: Address,
    faucet: Address,
}

/// Deploy the token and the faucet, and give the faucet 1000 tokens.
fn setup() -> Setup {
    let mut runtime = SorobanEnv::new();
    let env = runtime.env.clone();
    env.mock_all_auths();

    env.ledger().with_mut(|li| {
        li.sequence_number = 1_000;
        // new entries start with a short TTL, so a claim has to extend it
        li.min_persistent_entry_ttl = 4_096;
        li.max_entry_ttl = 1_000_000;
    });

    let admin = Address::generate(&env);

    let token = runtime.deploy_contract_with_args(
        TOKEN,
        (
            admin.clone(),
            String::from_str(&env, "Test Token"),
            String::from_str(&env, "TT"),
            7_u32,
        ),
    );

    let faucet =
        runtime.deploy_contract_with_args(FAUCET, (admin.clone(), token.clone(), AMOUNT, COOLDOWN));

    runtime.invoke_contract(
        &token,
        "mint",
        vec![faucet.into_val(&env), 1_000_i128.into_val(&env)],
    );

    Setup {
        runtime,
        admin,
        token,
        faucet,
    }
}

fn balance(s: &Setup, who: &Address) -> i128 {
    let env = &s.runtime.env;
    i128::from_val(
        env,
        &s.runtime
            .invoke_contract(&s.token, "balance", vec![who.into_val(env)]),
    )
}

fn can_claim(s: &Setup, user: &Address) -> bool {
    let env = &s.runtime.env;
    bool::from_val(
        env,
        &s.runtime
            .invoke_contract(&s.faucet, "canClaim", vec![user.into_val(env)]),
    )
}

fn next_claim_ledger(s: &Setup, user: &Address) -> u64 {
    let env = &s.runtime.env;
    u64::from_val(
        env,
        &s.runtime
            .invoke_contract(&s.faucet, "nextClaimLedger", vec![user.into_val(env)]),
    )
}

fn claim(s: &Setup, user: &Address) {
    let env = &s.runtime.env;
    s.runtime
        .invoke_contract(&s.faucet, "claim", vec![user.into_val(env)]);
}

/// Call `function` on the faucet and return whether it failed.
fn fails(s: &Setup, function: &str, args: Vec<Val>) -> bool {
    let env = &s.runtime.env;
    let mut args_soroban = soroban_sdk::vec![env];
    for arg in args {
        args_soroban.push_back(arg);
    }
    env.try_invoke_contract::<Val, soroban_sdk::Error>(
        &s.faucet,
        &Symbol::new(env, function),
        args_soroban,
    )
    .is_err()
}

fn advance_ledgers(s: &Setup, n: u32) {
    s.runtime
        .env
        .ledger()
        .with_mut(|li| li.sequence_number += n);
}

#[test]
fn example_faucet_claim() {
    let s = setup();
    let env = s.runtime.env.clone();
    let user = Address::generate(&env);

    assert!(can_claim(&s, &user));
    assert_eq!(next_claim_ledger(&s, &user), 0);

    claim(&s, &user);

    // the user authorized the claim
    let auths = env.auths();
    assert_eq!(auths[0].0, user);
    assert!(matches!(
        &auths[0].1.function,
        AuthorizedFunction::Contract((contract, function, _))
            if *contract == s.faucet && *function == Symbol::new(&env, "claim")
    ));

    assert_eq!(balance(&s, &user), AMOUNT);
    assert_eq!(balance(&s, &s.faucet), 1_000 - AMOUNT);
    assert!(!can_claim(&s, &user));
    assert_eq!(next_claim_ledger(&s, &user), 1_000 + COOLDOWN);

    // another user is not affected
    let other = Address::generate(&env);
    assert!(can_claim(&s, &other));
    claim(&s, &other);
    assert_eq!(balance(&s, &other), AMOUNT);
}

#[test]
fn example_faucet_cooldown() {
    let s = setup();
    let env = s.runtime.env.clone();
    let user = Address::generate(&env);

    claim(&s, &user);

    // a second claim in the same period fails, and nothing is paid
    assert!(fails(&s, "claim", vec![user.into_val(&env)]));
    assert_eq!(balance(&s, &user), AMOUNT);

    // still too early one ledger before the cooldown ends
    advance_ledgers(&s, COOLDOWN as u32 - 1);
    assert!(!can_claim(&s, &user));
    assert!(fails(&s, "claim", vec![user.into_val(&env)]));

    // the cooldown is over
    advance_ledgers(&s, 1);
    assert!(can_claim(&s, &user));
    claim(&s, &user);
    assert_eq!(balance(&s, &user), 2 * AMOUNT);
    assert_eq!(next_claim_ledger(&s, &user), 1_000 + 2 * COOLDOWN);
}

#[test]
fn example_faucet_claim_extends_the_instance_ttl() {
    let s = setup();
    let env = s.runtime.env.clone();
    let user = Address::generate(&env);

    let ttl = || env.as_contract(&s.faucet, || env.storage().instance().get_ttl());

    // a new contract starts with the minimum TTL, below the 17280 ledger threshold
    assert!(ttl() < 17_280);

    claim(&s, &user);

    // the claim extended it to about 30 days
    assert_eq!(ttl(), 518_400);
}

#[test]
fn example_faucet_admin_and_signatures() {
    let s = setup();
    let env = s.runtime.env.clone();
    let user = Address::generate(&env);

    s.runtime
        .invoke_contract(&s.faucet, "setAmount", vec![25_i128.into_val(&env)]);
    assert_eq!(env.auths()[0].0, s.admin);

    let amount = s.runtime.invoke_contract(&s.faucet, "claimAmount", vec![]);
    assert_eq!(i128::from_val(&env, &amount), 25);

    assert!(fails(&s, "setAmount", vec![0_i128.into_val(&env)]));

    // from now on nobody has signed anything
    env.set_auths(&[]);

    assert!(fails(&s, "claim", vec![user.into_val(&env)]));
    assert!(fails(&s, "setAmount", vec![50_i128.into_val(&env)]));
    assert_eq!(balance(&s, &user), 0);
}
