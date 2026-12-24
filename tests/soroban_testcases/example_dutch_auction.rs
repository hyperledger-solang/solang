// SPDX-License-Identifier: Apache-2.0

use crate::{compile_soroban, SorobanEnv};
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    Address, FromVal, IntoVal, String, Symbol, Val,
};

const TOKEN: &str = include_str!("../../examples/soroban/token.sol");
const AUCTION: &str = include_str!("../../examples/soroban/dutch_auction.sol");

const START: u64 = 1_000;
const DURATION: u64 = 100;
const LOT: i128 = 5;
const START_PRICE: i128 = 1_000;
const END_PRICE: i128 = 200;

struct Setup {
    runtime: SorobanEnv,
    auction: Address,
    lot_token: Address,
    pay_token: Address,
    seller: Address,
    buyer: Address,
}

/// Deploys the auction and two tokens. The seller owns the lot, the buyer owns 1000 to pay with.
fn setup() -> Setup {
    let mut runtime = SorobanEnv::new();
    runtime.env.ledger().set_timestamp(START);
    runtime.env.mock_all_auths();

    let seller = Address::generate(&runtime.env);
    let buyer = Address::generate(&runtime.env);
    let lot_token = deploy_token(&mut runtime, &seller, LOT);
    let pay_token = deploy_token(&mut runtime, &buyer, 1_000);
    let auction = runtime.deploy_contract(AUCTION);

    Setup {
        runtime,
        auction,
        lot_token,
        pay_token,
        seller,
        buyer,
    }
}

fn deploy_token(runtime: &mut SorobanEnv, owner: &Address, amount: i128) -> Address {
    let admin = Address::generate(&runtime.env);
    let name = String::from_str(&runtime.env, "Test Token");
    let symbol = String::from_str(&runtime.env, "TTK");
    let token = runtime.deploy_contract_with_args(TOKEN, (admin, name, symbol, 7_u32));

    let env = &runtime.env;
    let args = vec![owner.into_val(env), amount.into_val(env)];
    runtime.invoke_contract(&token, "mint", args);
    token
}

impl Setup {
    fn call(&self, function: &str, args: Vec<Val>) -> Val {
        self.runtime.invoke_contract(&self.auction, function, args)
    }

    fn call_fails(&self, function: &str, args: Vec<Val>) -> bool {
        let env = &self.runtime.env;
        env.cost_estimate().budget().reset_unlimited();
        let mut host_args = soroban_sdk::Vec::new(env);
        for arg in args {
            host_args.push_back(arg);
        }
        env.try_invoke_contract::<Val, Val>(&self.auction, &Symbol::new(env, function), host_args)
            .is_err()
    }

    fn start_args(&self, start_price: i128, end_price: i128) -> Vec<Val> {
        let env = &self.runtime.env;
        vec![
            self.seller.into_val(env),
            self.lot_token.into_val(env),
            self.pay_token.into_val(env),
            LOT.into_val(env),
            start_price.into_val(env),
            end_price.into_val(env),
            DURATION.into_val(env),
        ]
    }

    fn start(&self) {
        self.call("start", self.start_args(START_PRICE, END_PRICE));
    }

    fn buy_args(&self, max_price: i128) -> Vec<Val> {
        let env = &self.runtime.env;
        vec![self.buyer.into_val(env), max_price.into_val(env)]
    }

    fn price_at(&self, timestamp: u64) -> i128 {
        self.runtime.env.ledger().set_timestamp(timestamp);
        i128::from_val(&self.runtime.env, &self.call("price", vec![]))
    }

    fn balance(&self, token: &Address, owner: &Address) -> i128 {
        let env = &self.runtime.env;
        let args = vec![owner.into_val(env)];
        i128::from_val(env, &self.runtime.invoke_contract(token, "balance", args))
    }
}

#[test]
fn example_dutch_auction_compiles_without_warnings() {
    let ns = compile_soroban(AUCTION);
    assert_eq!(ns.diagnostics.count_warnings(), 0);
}

#[test]
fn example_dutch_auction_price_falls_linearly() {
    let s = setup();
    s.start();
    assert_eq!(s.balance(&s.lot_token, &s.auction), LOT);

    assert_eq!(s.price_at(START), 1_000);
    assert_eq!(s.price_at(START + 1), 992);
    assert_eq!(s.price_at(START + 50), 600);
    assert_eq!(s.price_at(START + 99), 208);
    assert_eq!(s.price_at(START + DURATION), END_PRICE);
    assert_eq!(s.price_at(START + 10 * DURATION), END_PRICE);
}

#[test]
fn example_dutch_auction_buy_at_current_price() {
    let s = setup();
    s.start();
    s.runtime.env.ledger().set_timestamp(START + 50);

    // The price is 600 now, so a limit of 599 is refused and nothing moves.
    assert!(s.call_fails("buy", s.buy_args(599)));
    assert_eq!(s.balance(&s.pay_token, &s.buyer), 1_000);
    assert_eq!(s.balance(&s.lot_token, &s.auction), LOT);

    // A higher limit still pays only the current price.
    let paid = s.call("buy", s.buy_args(700));
    assert_eq!(i128::from_val(&s.runtime.env, &paid), 600);
    assert_eq!(s.balance(&s.pay_token, &s.buyer), 400);
    assert_eq!(s.balance(&s.pay_token, &s.seller), 600);
    assert_eq!(s.balance(&s.lot_token, &s.buyer), LOT);
    assert_eq!(s.balance(&s.lot_token, &s.auction), 0);

    // The lot is gone, and the contract cannot be reused.
    assert!(s.call_fails("buy", s.buy_args(700)));
    assert!(s.call_fails("cancel", vec![]));
    assert!(s.call_fails("start", s.start_args(START_PRICE, END_PRICE)));
}

#[test]
fn example_dutch_auction_cancel_returns_lot() {
    let s = setup();
    s.start();
    assert_eq!(s.balance(&s.lot_token, &s.seller), 0);

    s.call("cancel", vec![]);
    assert_eq!(s.balance(&s.lot_token, &s.seller), LOT);
    assert!(s.call_fails("buy", s.buy_args(START_PRICE)));
}

#[test]
fn example_dutch_auction_requires_authorization() {
    let s = setup();
    s.runtime.env.set_auths(&[]);
    assert!(s.call_fails("start", s.start_args(START_PRICE, END_PRICE)));

    s.runtime.env.mock_all_auths();
    s.start();

    s.runtime.env.set_auths(&[]);
    assert!(s.call_fails("buy", s.buy_args(START_PRICE)));
    assert!(s.call_fails("cancel", vec![]));
    assert_eq!(s.balance(&s.lot_token, &s.auction), LOT);
}

#[test]
fn example_dutch_auction_rejects_bad_terms() {
    let s = setup();
    // The price would rise, or reach zero.
    assert!(s.call_fails("start", s.start_args(END_PRICE, START_PRICE)));
    assert!(s.call_fails("start", s.start_args(START_PRICE, 0)));
    // There is nothing to buy or cancel before the auction starts.
    assert!(s.call_fails("buy", s.buy_args(START_PRICE)));
    assert!(s.call_fails("cancel", vec![]));
}
