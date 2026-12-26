// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
use soroban_sdk::{testutils::Address as _, Address, BytesN, FromVal, IntoVal, U256};

const CONTRACT: &str = include_str!("../../examples/soroban/commit_reveal_voting.sol");

fn deploy() -> (SorobanEnv, Address, Address) {
    let mut runtime = SorobanEnv::new();
    let admin = Address::generate(&runtime.env);
    let addr = runtime.deploy_contract_with_args(CONTRACT, (admin.clone(),));
    (runtime, addr, admin)
}

fn phase(runtime: &SorobanEnv, addr: &Address) -> u64 {
    FromVal::from_val(
        &runtime.env,
        &runtime.invoke_contract(addr, "phase", vec![]),
    )
}

fn votes_for(runtime: &SorobanEnv, addr: &Address, choice: u64) -> u64 {
    FromVal::from_val(
        &runtime.env,
        &runtime.invoke_contract(addr, "votes_for", vec![choice.into_val(&runtime.env)]),
    )
}

fn commitment_for(runtime: &SorobanEnv, addr: &Address, choice: u64, salt: u64) -> BytesN<32> {
    FromVal::from_val(
        &runtime.env,
        &runtime.invoke_contract(
            addr,
            "commitment_for",
            vec![
                choice.into_val(&runtime.env),
                U256::from_u32(&runtime.env, salt as u32).into_val(&runtime.env),
            ],
        ),
    )
}

#[test]
fn example_commit_reveal_voting_full_round() {
    let (runtime, addr, admin) = deploy();
    let env = &runtime.env;
    runtime.env.mock_all_auths();

    // The constructor stored the admin and opened the commit phase.
    let stored_admin = Address::from_val(env, &runtime.invoke_contract(&addr, "admin", vec![]));
    assert_eq!(stored_admin, admin);
    assert_eq!(phase(&runtime, &addr), 0);
    assert_eq!(votes_for(&runtime, &addr, 1), 0);

    let alice = Address::generate(env);
    let bob = Address::generate(env);
    let alice_salt = 1111u64;
    let bob_salt = 2222u64;

    // Both voters commit hidden choices; the tally stays at zero.
    let alice_commitment = commitment_for(&runtime, &addr, 1, alice_salt);
    runtime.invoke_contract(
        &addr,
        "commit",
        vec![
            alice.clone().into_val(env),
            alice_commitment.clone().into_val(env),
        ],
    );
    let stored: U256 = FromVal::from_val(
        env,
        &runtime.invoke_contract(&addr, "commitments", vec![alice.clone().into_val(env)]),
    );
    assert_ne!(stored, U256::from_u32(env, 0));

    let bob_commitment = commitment_for(&runtime, &addr, 2, bob_salt);
    runtime.invoke_contract(
        &addr,
        "commit",
        vec![bob.clone().into_val(env), bob_commitment.into_val(env)],
    );

    // Committing twice and revealing early are both rejected.
    let logs = runtime.invoke_contract_expect_error(
        &addr,
        "commit",
        vec![alice.clone().into_val(env), alice_commitment.into_val(env)],
    );
    assert!(logs
        .iter()
        .any(|log| log.contains("require condition failed")));
    let logs = runtime.invoke_contract_expect_error(
        &addr,
        "reveal",
        vec![
            alice.clone().into_val(env),
            1u64.into_val(env),
            U256::from_u32(env, alice_salt as u32).into_val(env),
        ],
    );
    assert!(logs
        .iter()
        .any(|log| log.contains("require condition failed")));

    // The admin opens the reveal phase.
    runtime.invoke_contract(&addr, "start_reveal", vec![]);
    assert_eq!(phase(&runtime, &addr), 1);

    // A reveal with the wrong salt does not match the commitment.
    let logs = runtime.invoke_contract_expect_error(
        &addr,
        "reveal",
        vec![
            alice.clone().into_val(env),
            1u64.into_val(env),
            U256::from_u32(env, 9999).into_val(env),
        ],
    );
    assert!(logs
        .iter()
        .any(|log| log.contains("require condition failed")));
    assert_eq!(votes_for(&runtime, &addr, 1), 0);

    // Correct reveals are tallied, once per voter.
    runtime.invoke_contract(
        &addr,
        "reveal",
        vec![
            alice.clone().into_val(env),
            1u64.into_val(env),
            U256::from_u32(env, alice_salt as u32).into_val(env),
        ],
    );
    runtime.invoke_contract(
        &addr,
        "reveal",
        vec![
            bob.clone().into_val(env),
            2u64.into_val(env),
            U256::from_u32(env, bob_salt as u32).into_val(env),
        ],
    );
    let alice_revealed: bool = FromVal::from_val(
        env,
        &runtime.invoke_contract(&addr, "revealed", vec![alice.clone().into_val(env)]),
    );
    assert!(alice_revealed);
    let tally_one: u64 = FromVal::from_val(
        env,
        &runtime.invoke_contract(&addr, "tally", vec![1u64.into_val(env)]),
    );
    assert_eq!(tally_one, 1);
    assert_eq!(votes_for(&runtime, &addr, 1), 1);
    assert_eq!(votes_for(&runtime, &addr, 2), 1);

    let logs = runtime.invoke_contract_expect_error(
        &addr,
        "reveal",
        vec![
            alice.clone().into_val(env),
            1u64.into_val(env),
            U256::from_u32(env, alice_salt as u32).into_val(env),
        ],
    );
    assert!(logs
        .iter()
        .any(|log| log.contains("require condition failed")));

    // The admin closes the round; no more reveals are accepted.
    runtime.invoke_contract(&addr, "close", vec![]);
    assert_eq!(phase(&runtime, &addr), 2);
}

#[test]
fn example_commit_reveal_voting_commit_without_authorization_fails() {
    // No mock_all_auths here: commit() calls voter.requireAuth(), so a
    // call the voter has not authorized must fail.
    let (runtime, addr, _admin) = deploy();
    let alice = Address::generate(&runtime.env);
    let commitment = commitment_for(&runtime, &addr, 1, 1111);

    let logs = runtime.invoke_contract_expect_error(
        &addr,
        "commit",
        vec![
            alice.clone().into_val(&runtime.env),
            commitment.into_val(&runtime.env),
        ],
    );
    assert!(
        logs.iter().any(|log| log.contains("Auth")),
        "expected an authorization failure, got logs: {logs:?}"
    );
}
