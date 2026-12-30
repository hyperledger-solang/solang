// SPDX-License-Identifier: Apache-2.0

use crate::{compile_soroban, SorobanEnv};
use soroban_sdk::{
    testutils::{storage::Instance, Address as _, Ledger},
    vec as svec, Address, FromVal, IntoVal, String, Symbol, Val,
};

const TOKEN: &str = include_str!("../../examples/soroban/token.sol");
const SUBSCRIPTION: &str = include_str!("../../examples/soroban/subscription.sol");

const START: u64 = 1_000;
const PERIOD: u64 = 100;
const PRICE: i128 = 30;

struct Setup {
    runtime: SorobanEnv,
    contract: Address,
    token: Address,
    merchant: Address,
    subscriber: Address,
}

/// Deploys both contracts, gives the subscriber 100 tokens and approves `allowance` of them.
fn setup(allowance: i128) -> Setup {
    let mut runtime = SorobanEnv::new();
    runtime.env.ledger().set_timestamp(START);
    runtime.env.mock_all_auths();

    let admin = Address::generate(&runtime.env);
    let merchant = Address::generate(&runtime.env);
    let subscriber = Address::generate(&runtime.env);
    let name = String::from_str(&runtime.env, "Test Token");
    let symbol = String::from_str(&runtime.env, "TTK");

    let token = runtime.deploy_contract_with_args(TOKEN, (admin, name, symbol, 7_u32));
    let contract = runtime.deploy_contract_with_args(
        SUBSCRIPTION,
        (merchant.clone(), token.clone(), PRICE, PERIOD),
    );

    let env = &runtime.env;
    runtime.invoke_contract(
        &token,
        "mint",
        vec![subscriber.into_val(env), 100_i128.into_val(env)],
    );
    runtime.invoke_contract(
        &token,
        "approve",
        vec![
            subscriber.into_val(env),
            contract.into_val(env),
            allowance.into_val(env),
        ],
    );

    Setup {
        runtime,
        contract,
        token,
        merchant,
        subscriber,
    }
}

impl Setup {
    fn call(&self, function: &str) {
        let args = vec![self.subscriber.into_val(&self.runtime.env)];
        self.runtime.invoke_contract(&self.contract, function, args);
    }

    fn call_fails(&self, function: &str) -> bool {
        let env = &self.runtime.env;
        env.cost_estimate().budget().reset_unlimited();
        env.try_invoke_contract::<Val, Val>(
            &self.contract,
            &Symbol::new(env, function),
            svec![env, self.subscriber.into_val(env)],
        )
        .is_err()
    }

    fn balance(&self, owner: &Address) -> i128 {
        let env = &self.runtime.env;
        let args = vec![owner.into_val(env)];
        let balance = self.runtime.invoke_contract(&self.token, "balance", args);
        i128::from_val(env, &balance)
    }

    fn next_payment_at(&self) -> u64 {
        let env = &self.runtime.env;
        let args = vec![self.subscriber.into_val(env)];
        let due = self
            .runtime
            .invoke_contract(&self.contract, "next_payment_at", args);
        u64::from_val(env, &due)
    }

    fn set_time(&self, timestamp: u64) {
        self.runtime.env.ledger().set_timestamp(timestamp);
    }
}

#[test]
fn example_subscription_compiles_without_warnings() {
    let ns = compile_soroban(SUBSCRIPTION);
    assert_eq!(ns.diagnostics.count_warnings(), 0);
}

#[test]
fn example_subscription_payment_extends_instance_ttl() {
    let s = setup(100);
    let env = &s.runtime.env;
    let ttl = || env.as_contract(&s.contract, || env.storage().instance().get_ttl());

    assert!(ttl() < 518_400);
    s.call("subscribe");
    assert_eq!(ttl(), 2_073_600);
}

#[test]
fn example_subscription_charges_once_per_period() {
    let s = setup(100);
    assert_eq!(s.next_payment_at(), 0);

    s.call("subscribe");
    assert_eq!(s.balance(&s.merchant), PRICE);
    assert_eq!(s.balance(&s.subscriber), 100 - PRICE);
    assert_eq!(s.next_payment_at(), START + PERIOD);
    assert!(s.call_fails("subscribe"));

    // One second early.
    s.set_time(START + PERIOD - 1);
    assert!(s.call_fails("charge"));
    assert_eq!(s.balance(&s.merchant), PRICE);

    s.set_time(START + PERIOD);
    s.call("charge");
    assert_eq!(s.balance(&s.merchant), 2 * PRICE);
    assert!(s.call_fails("charge"));
}

#[test]
fn example_subscription_does_not_bill_missed_periods() {
    let s = setup(100);
    s.call("subscribe");

    let late = START + 5 * PERIOD;
    s.set_time(late);
    s.call("charge");
    assert_eq!(s.balance(&s.merchant), 2 * PRICE);
    assert_eq!(s.next_payment_at(), late + PERIOD);
    assert!(s.call_fails("charge"));
}

#[test]
fn example_subscription_cancel_stops_payments() {
    let s = setup(100);
    assert!(s.call_fails("charge"));
    assert!(s.call_fails("cancel"));

    s.call("subscribe");
    s.call("cancel");
    assert_eq!(s.next_payment_at(), 0);

    s.set_time(START + PERIOD);
    assert!(s.call_fails("charge"));
    assert_eq!(s.balance(&s.merchant), PRICE);

    // Coming back later works like a new subscription.
    s.call("subscribe");
    assert_eq!(s.balance(&s.merchant), 2 * PRICE);
}

#[test]
fn example_subscription_failed_payment_changes_nothing() {
    // Enough allowance for one payment only.
    let s = setup(PRICE);
    s.call("subscribe");

    s.set_time(START + PERIOD);
    assert!(s.call_fails("charge"));
    assert_eq!(s.balance(&s.merchant), PRICE);
    assert_eq!(s.next_payment_at(), START + PERIOD);
}

#[test]
fn example_subscription_only_subscriber_can_subscribe_or_cancel() {
    let s = setup(100);

    s.runtime.env.set_auths(&[]);
    assert!(s.call_fails("subscribe"));

    s.runtime.env.mock_all_auths();
    s.call("subscribe");

    s.runtime.env.set_auths(&[]);
    assert!(s.call_fails("cancel"));
    assert_eq!(s.next_payment_at(), START + PERIOD);

    // Taking a due payment needs no signature.
    s.set_time(START + PERIOD);
    s.call("charge");
    assert_eq!(s.balance(&s.merchant), 2 * PRICE);
}
