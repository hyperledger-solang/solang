// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
use soroban_sdk::{
    testutils::{Address as _, Ledger as _, MockAuth, MockAuthInvoke},
    vec, Address, Env, Error, IntoVal, Symbol, Val, Vec,
};

const SOURCE: &str = include_str!("../../examples/soroban/ownership_handover.sol");
const DEADLINE: u32 = 110;

struct Handover {
    env: Env,
    contract: Address,
    alice: Address,
    bob: Address,
}

impl Handover {
    fn new() -> Self {
        let mut runtime = SorobanEnv::new();
        runtime.env.ledger().set_sequence_number(100);
        let alice = Address::generate(&runtime.env);
        let bob = Address::generate(&runtime.env);
        let contract = runtime.deploy_contract_with_args(SOURCE, (alice.clone(),));

        Self {
            env: runtime.env,
            contract,
            alice,
            bob,
        }
    }

    fn authorize(&self, address: &Address, function: &str, args: Vec<Val>) {
        self.env.mock_auths(&[MockAuth {
            address,
            invoke: &MockAuthInvoke {
                contract: &self.contract,
                fn_name: function,
                args,
                sub_invokes: &[],
            },
        }]);
    }

    fn propose(&self) -> u64 {
        let args = vec![
            &self.env,
            self.bob.clone().into_val(&self.env),
            u64::from(DEADLINE).into_val(&self.env),
        ];
        self.authorize(&self.alice, "propose_owner", args.clone());
        let proposal = self.env.invoke_contract(
            &self.contract,
            &Symbol::new(&self.env, "propose_owner"),
            args,
        );
        let stored_proposal = self.env.invoke_contract::<u64>(
            &self.contract,
            &Symbol::new(&self.env, "proposal_id"),
            vec![&self.env],
        );
        assert_eq!(stored_proposal, proposal);
        proposal
    }

    fn owner(&self) -> Address {
        self.env.invoke_contract(
            &self.contract,
            &Symbol::new(&self.env, "owner"),
            vec![&self.env],
        )
    }

    fn pending_deadline(&self) -> u64 {
        self.env.invoke_contract(
            &self.contract,
            &Symbol::new(&self.env, "live_until"),
            vec![&self.env],
        )
    }

    fn assert_rejected(&self, function: &str, args: Vec<Val>) {
        let result = self.env.try_invoke_contract::<Val, Error>(
            &self.contract,
            &Symbol::new(&self.env, function),
            args,
        );
        assert!(result.is_err(), "{function} unexpectedly succeeded");
    }
}

#[test]
fn ownership_handover_changes_authority_on_acceptance() {
    let handover = Handover::new();
    let env = &handover.env;
    let proposal = handover.propose();
    assert_eq!(handover.owner(), handover.alice);

    let config = Symbol::new(env, "config");
    let set_config = Symbol::new(env, "set_config");
    let args = vec![env, 7_u32.into_val(env)];
    handover.authorize(&handover.bob, "set_config", args.clone());
    handover.assert_rejected("set_config", args.clone());
    handover.authorize(&handover.alice, "set_config", args.clone());
    env.invoke_contract::<()>(&handover.contract, &set_config, args);
    assert_eq!(
        env.invoke_contract::<u32>(&handover.contract, &config, vec![env]),
        7
    );

    env.ledger().set_sequence_number(DEADLINE);
    let accept = vec![env, proposal.into_val(env)];
    handover.authorize(&handover.bob, "accept_owner", accept.clone());
    env.invoke_contract::<()>(
        &handover.contract,
        &Symbol::new(env, "accept_owner"),
        accept,
    );
    assert_eq!(handover.owner(), handover.bob);
    assert_eq!(handover.pending_deadline(), 0);

    let args = vec![env, 9_u32.into_val(env)];
    handover.authorize(&handover.alice, "set_config", args.clone());
    handover.assert_rejected("set_config", args.clone());
    assert_eq!(
        env.invoke_contract::<u32>(&handover.contract, &config, vec![env]),
        7
    );
    handover.authorize(&handover.bob, "set_config", args.clone());
    env.invoke_contract::<()>(&handover.contract, &set_config, args);
    assert_eq!(
        env.invoke_contract::<u32>(&handover.contract, &config, vec![env]),
        9
    );
}

#[test]
fn ownership_handover_requires_the_expected_authorizer() {
    let handover = Handover::new();
    let env = &handover.env;
    let nomination = vec![
        env,
        handover.bob.clone().into_val(env),
        u64::from(DEADLINE).into_val(env),
    ];
    handover.authorize(&handover.bob, "propose_owner", nomination.clone());
    handover.assert_rejected("propose_owner", nomination);
    assert_eq!(handover.pending_deadline(), 0);

    let proposal = handover.propose();
    let args = vec![env, proposal.into_val(env)];
    env.mock_auths(&[]);
    handover.assert_rejected("accept_owner", args.clone());
    handover.authorize(&handover.alice, "accept_owner", args.clone());
    handover.assert_rejected("accept_owner", args);

    handover.authorize(&handover.bob, "cancel_owner", vec![env]);
    handover.assert_rejected("cancel_owner", vec![env]);
    assert_eq!(handover.owner(), handover.alice);
    assert_eq!(handover.pending_deadline(), u64::from(DEADLINE));
}

#[test]
fn ownership_handover_rejects_cancelled_and_replaced_proposals() {
    let handover = Handover::new();
    let env = &handover.env;
    let first = handover.propose();

    handover.authorize(&handover.alice, "cancel_owner", vec![env]);
    env.invoke_contract::<()>(
        &handover.contract,
        &Symbol::new(env, "cancel_owner"),
        vec![env],
    );
    assert_eq!(handover.pending_deadline(), 0);
    let args = vec![env, first.into_val(env)];
    handover.authorize(&handover.bob, "accept_owner", args.clone());
    handover.assert_rejected("accept_owner", args);

    let second = handover.propose();
    let third = handover.propose();
    assert!(first < second && second < third);
    let args = vec![env, second.into_val(env)];
    handover.authorize(&handover.bob, "accept_owner", args.clone());
    handover.assert_rejected("accept_owner", args);
    assert_eq!(handover.owner(), handover.alice);
    assert_eq!(handover.pending_deadline(), u64::from(DEADLINE));
}

#[test]
fn ownership_handover_rejects_past_deadlines_and_expired_acceptance() {
    let handover = Handover::new();
    let env = &handover.env;
    let past_deadline = vec![
        env,
        handover.bob.clone().into_val(env),
        99_u64.into_val(env),
    ];
    handover.authorize(&handover.alice, "propose_owner", past_deadline.clone());
    handover.assert_rejected("propose_owner", past_deadline);
    assert_eq!(handover.pending_deadline(), 0);

    let proposal = handover.propose();
    env.ledger().set_sequence_number(DEADLINE + 1);
    let args = vec![env, proposal.into_val(env)];
    handover.authorize(&handover.bob, "accept_owner", args.clone());
    handover.assert_rejected("accept_owner", args);
    assert_eq!(handover.owner(), handover.alice);
}
