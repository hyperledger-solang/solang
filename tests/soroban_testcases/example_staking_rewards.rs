// SPDX-License-Identifier: Apache-2.0

use crate::{compile_soroban, SorobanEnv};
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, FromVal, IntoVal, Val,
};

const TOKEN: &str = include_str!("../../examples/soroban/token.sol");
const STAKING: &str = include_str!("../../examples/soroban/staking_rewards.sol");

struct Setup {
    runtime: SorobanEnv,
    staking: Address,
    staking_token: Address,
    reward_token: Address,
    alice: Address,
    bob: Address,
}

impl Setup {
    /// Alice and Bob get 1000 staking tokens each, the admin gets 1000 reward tokens.
    fn new() -> Self {
        let mut runtime = SorobanEnv::new();
        runtime.env.mock_all_auths();
        runtime.env.ledger().set_timestamp(1000);

        let admin = Address::generate(&runtime.env);
        let alice = Address::generate(&runtime.env);
        let bob = Address::generate(&runtime.env);

        let name = soroban_sdk::String::from_str(&runtime.env, "Token");
        let token_args = (admin.clone(), name.clone(), name, 7_u32);
        let staking_token = runtime.deploy_contract_with_args(TOKEN, token_args.clone());
        let reward_token = runtime.deploy_contract_with_args(TOKEN, token_args);
        let staking = runtime.deploy_contract_with_args(
            STAKING,
            (admin.clone(), staking_token.clone(), reward_token.clone()),
        );

        let setup = Setup {
            runtime,
            staking,
            staking_token,
            reward_token,
            alice,
            bob,
        };
        setup.mint(&setup.staking_token, &setup.alice);
        setup.mint(&setup.staking_token, &setup.bob);
        setup.mint(&setup.reward_token, &admin);
        setup
    }

    fn mint(&self, token: &Address, to: &Address) {
        let args = vec![self.val(to), 1000_i128.into_val(&self.runtime.env)];
        self.runtime.invoke_contract(token, "mint", args);
    }

    fn val(&self, address: &Address) -> Val {
        address.into_val(&self.runtime.env)
    }

    fn set_time(&self, timestamp: u64) {
        self.runtime.env.ledger().set_timestamp(timestamp);
    }

    fn fund(&self, amount: i128, duration: u64) {
        let env = &self.runtime.env;
        let args = vec![amount.into_val(env), duration.into_val(env)];
        self.runtime.invoke_contract(&self.staking, "fund", args);
    }

    fn stake(&self, user: &Address, amount: i128) {
        let args = vec![self.val(user), amount.into_val(&self.runtime.env)];
        self.runtime.invoke_contract(&self.staking, "stake", args);
    }

    fn withdraw(&self, user: &Address, amount: i128) {
        let args = vec![self.val(user), amount.into_val(&self.runtime.env)];
        self.runtime
            .invoke_contract(&self.staking, "withdraw", args);
    }

    fn number(&self, contract: &Address, function: &str, user: &Address) -> i128 {
        let res = self
            .runtime
            .invoke_contract(contract, function, vec![self.val(user)]);
        i128::from_val(&self.runtime.env, &res)
    }

    fn earned(&self, user: &Address) -> i128 {
        self.number(&self.staking, "earned", user)
    }

    fn claim(&self, user: &Address) -> i128 {
        self.number(&self.staking, "claim", user)
    }

    fn assert_fails(&self, function: &str, args: Vec<Val>, message: &str) {
        let logs = self
            .runtime
            .invoke_contract_expect_error(&self.staking, function, args);
        assert!(
            logs.iter().any(|log| log.contains(message)),
            "{function}: expected {message:?} in {logs:?}"
        );
    }
}

#[test]
fn staking_rewards_no_warnings() {
    let diagnostics = compile_soroban(STAKING).diagnostics;
    assert!(!diagnostics.any_errors());
    assert_eq!(diagnostics.count_warnings(), 0, "{diagnostics:?}");
}

#[test]
fn staking_rewards_split_by_stake_and_time() {
    let setup = Setup::new();
    let (alice, bob) = (&setup.alice, &setup.bob);

    // 10 reward tokens per second for 100 seconds.
    setup.fund(1000, 100);
    setup.stake(alice, 160);

    // Alice was alone for 20 seconds.
    setup.set_time(1020);
    setup.stake(bob, 40);
    assert_eq!(setup.earned(alice), 200);
    assert_eq!(setup.earned(bob), 0);

    // 40 seconds split 4 to 1.
    setup.set_time(1060);
    setup.withdraw(alice, 120);
    assert_eq!(setup.earned(alice), 520);
    assert_eq!(setup.earned(bob), 80);
    assert_eq!(setup.number(&setup.staking, "staked_balance", alice), 40);
    assert_eq!(setup.number(&setup.staking_token, "balance", alice), 960);

    // 40 seconds split evenly. Nothing is earned after the period ends.
    setup.set_time(5000);
    assert_eq!(setup.claim(alice), 720);
    assert_eq!(setup.claim(bob), 280);
    assert_eq!(setup.number(&setup.reward_token, "balance", alice), 720);
    assert_eq!(setup.number(&setup.reward_token, "balance", bob), 280);

    setup.withdraw(alice, 40);
    setup.withdraw(bob, 40);
    assert_eq!(setup.number(&setup.staking_token, "balance", alice), 1000);
    assert_eq!(setup.number(&setup.staking_token, "balance", bob), 1000);
}

#[test]
fn staking_rewards_second_period() {
    let setup = Setup::new();
    let alice = &setup.alice;

    setup.fund(400, 100);
    setup.stake(alice, 10);

    // The gap between the two periods pays nothing.
    setup.set_time(1200);
    assert_eq!(setup.earned(alice), 400);
    setup.fund(600, 100);
    assert_eq!(setup.earned(alice), 400);

    setup.set_time(1250);
    assert_eq!(setup.claim(alice), 700);
    setup.set_time(1300);
    assert_eq!(setup.claim(alice), 300);
}

#[test]
fn staking_rewards_rejects_bad_calls() {
    let setup = Setup::new();
    let env = &setup.runtime.env;
    let alice = &setup.alice;
    let failed = "require condition failed";

    setup.fund(500, 100);
    setup.stake(alice, 100);
    setup.stake(&setup.bob, 100);

    let amount = |amount: i128| vec![setup.val(alice), amount.into_val(env)];
    setup.assert_fails("stake", amount(0), failed);
    setup.assert_fails("withdraw", amount(-1), failed);
    // The contract holds enough for this, but part of it is Bob's.
    setup.assert_fails("withdraw", amount(101), failed);

    // The first period is still running.
    let fund_args = vec![500_i128.into_val(env), 100_u64.into_val(env)];
    setup.assert_fails("fund", fund_args, failed);

    // A second claim has nothing left to pay.
    setup.set_time(1050);
    assert_eq!(setup.claim(alice), 125);
    setup.assert_fails("claim", vec![setup.val(alice)], failed);
    assert_eq!(setup.number(&setup.reward_token, "balance", alice), 125);
}

#[test]
fn staking_rewards_needs_authorization() {
    let setup = Setup::new();
    let env = &setup.runtime.env;
    let alice = &setup.alice;

    setup.fund(500, 100);
    setup.stake(alice, 100);
    setup.set_time(1100);

    env.set_auths(&[]);
    let user_args = || vec![setup.val(alice), 100_i128.into_val(env)];
    let fund_args = vec![500_i128.into_val(env), 100_u64.into_val(env)];
    let failed = "Error(Auth, InvalidAction)";
    setup.assert_fails("stake", user_args(), failed);
    setup.assert_fails("withdraw", user_args(), failed);
    setup.assert_fails("claim", vec![setup.val(alice)], failed);
    setup.assert_fails("fund", fund_args, failed);

    assert_eq!(setup.earned(alice), 500);
    assert_eq!(setup.number(&setup.staking, "staked_balance", alice), 100);
}
