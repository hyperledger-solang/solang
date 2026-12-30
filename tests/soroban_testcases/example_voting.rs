// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
use soroban_sdk::{
    testutils::{Address as _, Ledger, MockAuth, MockAuthInvoke},
    Address, FromVal, IntoVal,
};

const VOTING_SRC: &str = include_str!("../../examples/soroban/voting.sol");

fn setup_voting(deadline: u64, initial_timestamp: u64) -> (SorobanEnv, Address, Address) {
    let mut runtime = SorobanEnv::new();
    runtime.env.ledger().with_mut(|li| {
        li.timestamp = initial_timestamp;
    });

    let admin = Address::generate(&runtime.env);
    let contract = runtime.deploy_contract_with_args(VOTING_SRC, (admin.clone(), deadline));

    (runtime, admin, contract)
}

#[test]
fn example_voting_add_proposals_and_tally_votes() {
    let (runtime, _admin, contract) = setup_voting(1000, 100);
    let alice = Address::generate(&runtime.env);
    let bob = Address::generate(&runtime.env);

    runtime.env.mock_all_auths();

    let p0 = u32::from_val(
        &runtime.env,
        &runtime.invoke_contract(&contract, "add_proposal", vec![]),
    );
    let p1 = u32::from_val(
        &runtime.env,
        &runtime.invoke_contract(&contract, "add_proposal", vec![]),
    );
    assert_eq!(p0, 0);
    assert_eq!(p1, 1);

    runtime.invoke_contract(
        &contract,
        "vote",
        vec![
            alice.clone().into_val(&runtime.env),
            0_u32.into_val(&runtime.env),
        ],
    );
    runtime.invoke_contract(
        &contract,
        "vote",
        vec![
            bob.clone().into_val(&runtime.env),
            0_u32.into_val(&runtime.env),
        ],
    );

    let tally_0 = u64::from_val(
        &runtime.env,
        &runtime.invoke_contract(&contract, "get_votes", vec![0_u32.into_val(&runtime.env)]),
    );
    let tally_1 = u64::from_val(
        &runtime.env,
        &runtime.invoke_contract(&contract, "get_votes", vec![1_u32.into_val(&runtime.env)]),
    );
    let alice_voted = bool::from_val(
        &runtime.env,
        &runtime.invoke_contract(&contract, "voted", vec![alice.into_val(&runtime.env)]),
    );

    assert_eq!(tally_0, 2);
    assert_eq!(tally_1, 0);
    assert!(alice_voted);
}

#[test]
fn example_voting_rejects_double_vote() {
    let (runtime, _admin, contract) = setup_voting(1000, 100);
    let alice = Address::generate(&runtime.env);

    runtime.env.mock_all_auths();
    runtime.invoke_contract(&contract, "add_proposal", vec![]);
    runtime.invoke_contract(
        &contract,
        "vote",
        vec![
            alice.clone().into_val(&runtime.env),
            0_u32.into_val(&runtime.env),
        ],
    );

    let err = runtime.invoke_contract_expect_error(
        &contract,
        "vote",
        vec![alice.into_val(&runtime.env), 0_u32.into_val(&runtime.env)],
    );
    assert!(!err.is_empty());
}

#[test]
fn example_voting_rejects_unauthorized_add_proposal() {
    let (runtime, _admin, contract) = setup_voting(1000, 100);

    let err = runtime.invoke_contract_expect_error(&contract, "add_proposal", vec![]);
    assert!(!err.is_empty());
}

#[test]
fn example_voting_rejects_unauthorized_vote() {
    let (runtime, admin, contract) = setup_voting(1000, 100);
    let alice = Address::generate(&runtime.env);

    runtime.env.mock_auths(&[MockAuth {
        address: &admin,
        invoke: &MockAuthInvoke {
            contract: &contract,
            fn_name: "add_proposal",
            args: soroban_sdk::vec![&runtime.env],
            sub_invokes: &[],
        },
    }]);
    runtime.invoke_contract(&contract, "add_proposal", vec![]);

    // No voter auth mocked -> voter.requireAuth() must fail.
    let err = runtime.invoke_contract_expect_error(
        &contract,
        "vote",
        vec![alice.into_val(&runtime.env), 0_u32.into_val(&runtime.env)],
    );
    assert!(!err.is_empty());
}

#[test]
fn example_voting_rejects_vote_after_deadline() {
    let (runtime, _admin, contract) = setup_voting(1000, 100);
    let alice = Address::generate(&runtime.env);

    runtime.env.mock_all_auths();
    runtime.invoke_contract(&contract, "add_proposal", vec![]);

    runtime.env.ledger().with_mut(|li| {
        li.timestamp = 1000;
    });

    let err = runtime.invoke_contract_expect_error(
        &contract,
        "vote",
        vec![alice.into_val(&runtime.env), 0_u32.into_val(&runtime.env)],
    );
    assert!(!err.is_empty());
}
