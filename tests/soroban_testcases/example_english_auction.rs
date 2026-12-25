// SPDX-License-Identifier: Apache-2.0

use crate::{compile_soroban, SorobanEnv};
use solang_parser::diagnostics::Level;
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, FromVal, IntoVal, Symbol, Val, Vec as SorobanVec,
};

const ENGLISH_AUCTION_SRC: &str = include_str!("../../examples/soroban/english_auction.sol");

const TOKEN_SRC: &str = r#"
contract token {
    address public instance admin;
    mapping(address => int128) public persistent balances;

    constructor(address _admin) {
        admin = _admin;
    }

    function mint(address to, int128 amount) public {
        admin.requireAuth();
        balances[to] = balances[to] + amount;
    }

    function transfer(address from, address to, int128 amount) public {
        from.requireAuth();
        require(balances[from] >= amount, "Insufficient balance");
        balances[from] = balances[from] - amount;
        balances[to] = balances[to] + amount;
    }

    function balance(address addr) public view returns (int128) {
        return balances[addr];
    }
}
"#;

fn setup() -> (SorobanEnv, Address, Address, Address, Address, Address) {
    let mut runtime = SorobanEnv::new();
    runtime.env.ledger().with_mut(|li| li.timestamp = 1000);

    let admin = Address::generate(&runtime.env);
    let seller = Address::generate(&runtime.env);
    let alice = Address::generate(&runtime.env);
    let bob = Address::generate(&runtime.env);

    let token = runtime.deploy_contract_with_args(TOKEN_SRC, (admin,));
    let auction = runtime.deploy_contract_with_args(
        ENGLISH_AUCTION_SRC,
        (seller.clone(), token.clone(), 100i128, 500u64),
    );

    (runtime, token, auction, seller, alice, bob)
}

fn balance(runtime: &SorobanEnv, token: &Address, owner: &Address) -> i128 {
    let val = runtime.invoke_contract(token, "balance", vec![owner.clone().into_val(&runtime.env)]);
    i128::from_val(&runtime.env, &val)
}

#[test]
fn example_english_auction_compiles_without_warnings() {
    let ns = compile_soroban(ENGLISH_AUCTION_SRC);
    let issues: Vec<_> = ns
        .diagnostics
        .iter()
        .filter(|d| matches!(d.level, Level::Error | Level::Warning))
        .collect();
    assert!(issues.is_empty(), "unexpected diagnostics: {issues:?}");
}

#[test]
fn example_english_auction_bid_outbid_withdraw_and_end() {
    let (runtime, token, auction, seller, alice, bob) = setup();
    let env = &runtime.env;
    env.mock_all_auths();

    runtime.invoke_contract(
        &token,
        "mint",
        vec![alice.clone().into_val(env), 500i128.into_val(env)],
    );
    runtime.invoke_contract(
        &token,
        "mint",
        vec![bob.clone().into_val(env), 500i128.into_val(env)],
    );

    // Alice bids 150
    runtime.invoke_contract(
        &auction,
        "bid",
        vec![alice.clone().into_val(env), 150i128.into_val(env)],
    );
    assert_eq!(balance(&runtime, &token, &alice), 350);

    // Bob outbids with 250
    runtime.invoke_contract(
        &auction,
        "bid",
        vec![bob.clone().into_val(env), 250i128.into_val(env)],
    );
    assert_eq!(balance(&runtime, &token, &bob), 250);

    // Alice withdraws her refunded 150
    let withdrawn = i128::from_val(
        env,
        &runtime.invoke_contract(&auction, "withdraw", vec![alice.clone().into_val(env)]),
    );
    assert_eq!(withdrawn, 150);
    assert_eq!(balance(&runtime, &token, &alice), 500);

    // Advance timestamp past end_time (1000 + 500 = 1500) and end auction
    env.ledger().with_mut(|li| li.timestamp = 1500);
    runtime.invoke_contract(&auction, "end", vec![]);

    assert_eq!(balance(&runtime, &token, &seller), 250);
    let is_ended = bool::from_val(env, &runtime.invoke_contract(&auction, "ended", vec![]));
    assert!(is_ended);
}

#[test]
fn example_english_auction_rejects_unauthorized_bid_and_end() {
    let (runtime, token, auction, _seller, alice, _bob) = setup();
    let env = &runtime.env;

    env.mock_all_auths();
    runtime.invoke_contract(
        &token,
        "mint",
        vec![alice.clone().into_val(env), 500i128.into_val(env)],
    );

    // Clear auths: bid without Alice's auth must fail
    env.set_auths(&[]);
    let mut bid_args = SorobanVec::new(env);
    bid_args.push_back(alice.into_val(env));
    bid_args.push_back(150i128.into_val(env));
    let bid_res = env.try_invoke_contract::<Val, soroban_sdk::Error>(
        &auction,
        &Symbol::new(env, "bid"),
        bid_args,
    );
    assert!(bid_res.is_err(), "expected unauthorized bid to fail");

    // Advance past deadline, but calling end() without seller auth must fail
    env.ledger().with_mut(|li| li.timestamp = 1500);
    let end_res = env.try_invoke_contract::<Val, soroban_sdk::Error>(
        &auction,
        &Symbol::new(env, "end"),
        SorobanVec::new(env),
    );
    assert!(end_res.is_err(), "expected unauthorized end to fail");
}

#[test]
fn example_english_auction_rejects_early_end_and_low_bid() {
    let (runtime, token, auction, _seller, alice, _bob) = setup();
    let env = &runtime.env;
    env.mock_all_auths();

    runtime.invoke_contract(
        &token,
        "mint",
        vec![alice.clone().into_val(env), 500i128.into_val(env)],
    );

    // Bid equal to starting_bid (100) must revert
    let mut low_args = SorobanVec::new(env);
    low_args.push_back(alice.into_val(env));
    low_args.push_back(100i128.into_val(env));
    let low_res = env.try_invoke_contract::<Val, soroban_sdk::Error>(
        &auction,
        &Symbol::new(env, "bid"),
        low_args,
    );
    assert!(low_res.is_err(), "expected bid <= highest_bid to revert");

    // Ending before end_time (1000 < 1500) must revert
    let early_end = env.try_invoke_contract::<Val, soroban_sdk::Error>(
        &auction,
        &Symbol::new(env, "end"),
        SorobanVec::new(env),
    );
    assert!(early_end.is_err(), "expected early end() to revert");
}
