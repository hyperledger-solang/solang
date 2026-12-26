// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    Address, FromVal, IntoVal,
};

const TOKEN_SRC: &str = r#"
contract token {
    address instance admin;
    mapping(address => int128) persistent balances;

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

const AUCTION_SRC: &str = include_str!("../../examples/soroban/english_auction.sol");

fn deploy_token(runtime: &mut SorobanEnv) -> Address {
    let admin = Address::generate(&runtime.env);
    runtime.deploy_contract_with_args(TOKEN_SRC, (admin,))
}

fn mint(runtime: &SorobanEnv, token: &Address, to: &Address, amount: i128) {
    runtime.invoke_contract(
        token,
        "mint",
        vec![
            to.clone().into_val(&runtime.env),
            amount.into_val(&runtime.env),
        ],
    );
}

fn balance_of(runtime: &SorobanEnv, token: &Address, addr: &Address) -> i128 {
    let raw = runtime.invoke_contract(token, "balance", vec![addr.clone().into_val(&runtime.env)]);
    i128::from_val(&runtime.env, &raw)
}

#[test]
fn example_english_auction_compiles_without_warnings() {
    let mut cache = solang::file_resolver::FileResolver::default();
    cache.set_file_contents("english_auction.sol", AUCTION_SRC.to_string());
    let ns = solang::parse_and_resolve(
        std::ffi::OsStr::new("english_auction.sol"),
        &mut cache,
        solang::Target::Soroban,
    );
    let warnings_or_errors: Vec<_> = ns
        .diagnostics
        .iter()
        .filter(|d| {
            matches!(
                d.level,
                solang_parser::diagnostics::Level::Warning
                    | solang_parser::diagnostics::Level::Error
            )
        })
        .collect();
    assert!(
        warnings_or_errors.is_empty(),
        "expected no warnings or errors, got: {warnings_or_errors:?}"
    );
}

#[test]
fn example_english_auction_bid_outbid_withdraw_and_settle() {
    let mut runtime = SorobanEnv::new();
    runtime.env.ledger().set_timestamp(1_000);

    let token = deploy_token(&mut runtime);
    let seller = Address::generate(&runtime.env);
    let auction = runtime.deploy_contract_with_args(
        AUCTION_SRC,
        (seller.clone(), token.clone(), 100_i128, 300_u64),
    );

    runtime.env.mock_all_auths();

    let alice = Address::generate(&runtime.env);
    let bob = Address::generate(&runtime.env);
    mint(&runtime, &token, &alice, 500);
    mint(&runtime, &token, &bob, 500);

    // Alice bids 150, then Bob outbids with 220.
    runtime.invoke_contract(
        &auction,
        "bid",
        vec![
            alice.clone().into_val(&runtime.env),
            150_i128.into_val(&runtime.env),
        ],
    );
    runtime.invoke_contract(
        &auction,
        "bid",
        vec![
            bob.clone().into_val(&runtime.env),
            220_i128.into_val(&runtime.env),
        ],
    );

    let highest = i128::from_val(
        &runtime.env,
        &runtime.invoke_contract(&auction, "get_highest_bid", vec![]),
    );
    assert_eq!(highest, 220);

    let pending_alice = i128::from_val(
        &runtime.env,
        &runtime.invoke_contract(
            &auction,
            "get_pending_return",
            vec![alice.clone().into_val(&runtime.env)],
        ),
    );
    assert_eq!(pending_alice, 150);

    // Alice withdraws her outbid funds.
    let refunded = i128::from_val(
        &runtime.env,
        &runtime.invoke_contract(
            &auction,
            "withdraw",
            vec![alice.clone().into_val(&runtime.env)],
        ),
    );
    assert_eq!(refunded, 150);
    assert_eq!(balance_of(&runtime, &token, &alice), 500);

    // Advance past end_time (1000 + 300 = 1300) and settle to seller.
    runtime.env.ledger().set_timestamp(1_300);
    runtime.invoke_contract(&auction, "end_auction", vec![]);

    let ended = bool::from_val(
        &runtime.env,
        &runtime.invoke_contract(&auction, "is_ended", vec![]),
    );
    assert!(ended);
    assert_eq!(balance_of(&runtime, &token, &seller), 220);
    assert_eq!(balance_of(&runtime, &token, &bob), 280);
    assert_eq!(balance_of(&runtime, &token, &auction), 0);
}

#[test]
#[should_panic]
fn example_english_auction_bid_requires_auth() {
    let mut runtime = SorobanEnv::new();
    runtime.env.ledger().set_timestamp(1_000);

    let token = deploy_token(&mut runtime);
    let seller = Address::generate(&runtime.env);
    let auction =
        runtime.deploy_contract_with_args(AUCTION_SRC, (seller, token.clone(), 100_i128, 300_u64));

    runtime.env.mock_all_auths();
    let alice = Address::generate(&runtime.env);
    mint(&runtime, &token, &alice, 500);

    // Clear auths: bid must fail bidder.requireAuth().
    runtime.env.set_auths(&[]);
    runtime.invoke_contract(
        &auction,
        "bid",
        vec![
            alice.into_val(&runtime.env),
            150_i128.into_val(&runtime.env),
        ],
    );
}

#[test]
#[should_panic]
fn example_english_auction_end_before_deadline_fails() {
    let mut runtime = SorobanEnv::new();
    runtime.env.ledger().set_timestamp(1_000);

    let token = deploy_token(&mut runtime);
    let seller = Address::generate(&runtime.env);
    let auction =
        runtime.deploy_contract_with_args(AUCTION_SRC, (seller, token, 100_i128, 300_u64));

    runtime.env.mock_all_auths();
    runtime.env.ledger().set_timestamp(1_299);
    runtime.invoke_contract(&auction, "end_auction", vec![]);
}

#[test]
#[should_panic]
fn example_english_auction_bid_after_deadline_fails() {
    let mut runtime = SorobanEnv::new();
    runtime.env.ledger().set_timestamp(1_000);

    let token = deploy_token(&mut runtime);
    let seller = Address::generate(&runtime.env);
    let auction =
        runtime.deploy_contract_with_args(AUCTION_SRC, (seller, token.clone(), 100_i128, 300_u64));

    runtime.env.mock_all_auths();
    let alice = Address::generate(&runtime.env);
    mint(&runtime, &token, &alice, 500);

    runtime.env.ledger().set_timestamp(1_300);
    runtime.invoke_contract(
        &auction,
        "bid",
        vec![
            alice.into_val(&runtime.env),
            150_i128.into_val(&runtime.env),
        ],
    );
}
