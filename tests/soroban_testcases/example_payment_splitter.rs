// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
use soroban_sdk::{testutils::Address as _, Address, FromVal, IntoVal};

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

const SPLITTER_SRC: &str = include_str!("../../examples/soroban/payment_splitter.sol");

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
fn example_payment_splitter_compiles_without_warnings() {
    let mut cache = solang::file_resolver::FileResolver::default();
    cache.set_file_contents("payment_splitter.sol", SPLITTER_SRC.to_string());
    let ns = solang::parse_and_resolve(
        std::ffi::OsStr::new("payment_splitter.sol"),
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
fn example_payment_splitter_splits_across_deposits() {
    let mut runtime = SorobanEnv::new();
    let token = deploy_token(&mut runtime);
    let admin = Address::generate(&runtime.env);
    let splitter = runtime.deploy_contract_with_args(SPLITTER_SRC, (admin.clone(), token.clone()));

    runtime.env.mock_all_auths();

    let alice = Address::generate(&runtime.env);
    let bob = Address::generate(&runtime.env);
    let payer = Address::generate(&runtime.env);

    mint(&runtime, &token, &payer, 1_000);

    // Register payees with 70/30 shares.
    runtime.invoke_contract(
        &splitter,
        "add_payee",
        vec![
            alice.clone().into_val(&runtime.env),
            70_i128.into_val(&runtime.env),
        ],
    );
    runtime.invoke_contract(
        &splitter,
        "add_payee",
        vec![
            bob.clone().into_val(&runtime.env),
            30_i128.into_val(&runtime.env),
        ],
    );

    let total_shares = i128::from_val(
        &runtime.env,
        &runtime.invoke_contract(&splitter, "get_total_shares", vec![]),
    );
    assert_eq!(total_shares, 100);

    // First deposit: 400 tokens -> Alice gets 280, Bob gets 120.
    runtime.invoke_contract(
        &splitter,
        "deposit",
        vec![
            payer.clone().into_val(&runtime.env),
            400_i128.into_val(&runtime.env),
        ],
    );

    let alice_paid = i128::from_val(
        &runtime.env,
        &runtime.invoke_contract(
            &splitter,
            "release",
            vec![alice.clone().into_val(&runtime.env)],
        ),
    );
    assert_eq!(alice_paid, 280);
    assert_eq!(balance_of(&runtime, &token, &alice), 280);

    // Second deposit: 600 tokens -> total received is 1000.
    // Alice is owed 700 - 280 = 420; Bob is owed 300 - 0 = 300.
    runtime.invoke_contract(
        &splitter,
        "deposit",
        vec![
            payer.clone().into_val(&runtime.env),
            600_i128.into_val(&runtime.env),
        ],
    );

    let bob_due = i128::from_val(
        &runtime.env,
        &runtime.invoke_contract(
            &splitter,
            "releasable",
            vec![bob.clone().into_val(&runtime.env)],
        ),
    );
    assert_eq!(bob_due, 300);

    let bob_paid = i128::from_val(
        &runtime.env,
        &runtime.invoke_contract(
            &splitter,
            "release",
            vec![bob.clone().into_val(&runtime.env)],
        ),
    );
    assert_eq!(bob_paid, 300);

    let alice_second = i128::from_val(
        &runtime.env,
        &runtime.invoke_contract(
            &splitter,
            "release",
            vec![alice.clone().into_val(&runtime.env)],
        ),
    );
    assert_eq!(alice_second, 420);

    assert_eq!(balance_of(&runtime, &token, &alice), 700);
    assert_eq!(balance_of(&runtime, &token, &bob), 300);
    assert_eq!(balance_of(&runtime, &token, &splitter), 0);

    let total_released = i128::from_val(
        &runtime.env,
        &runtime.invoke_contract(&splitter, "get_total_released", vec![]),
    );
    assert_eq!(total_released, 1_000);
}

#[test]
#[should_panic]
fn example_payment_splitter_add_payee_requires_admin_auth() {
    let mut runtime = SorobanEnv::new();
    let token = deploy_token(&mut runtime);
    let admin = Address::generate(&runtime.env);
    let splitter = runtime.deploy_contract_with_args(SPLITTER_SRC, (admin, token));

    // No auth mocked: add_payee must fail admin.requireAuth().
    let alice = Address::generate(&runtime.env);
    runtime.invoke_contract(
        &splitter,
        "add_payee",
        vec![alice.into_val(&runtime.env), 50_i128.into_val(&runtime.env)],
    );
}

#[test]
#[should_panic]
fn example_payment_splitter_release_without_auth_fails() {
    let mut runtime = SorobanEnv::new();
    let token = deploy_token(&mut runtime);
    let admin = Address::generate(&runtime.env);
    let splitter = runtime.deploy_contract_with_args(SPLITTER_SRC, (admin, token.clone()));

    runtime.env.mock_all_auths();
    let alice = Address::generate(&runtime.env);
    let payer = Address::generate(&runtime.env);
    mint(&runtime, &token, &payer, 100);
    runtime.invoke_contract(
        &splitter,
        "add_payee",
        vec![
            alice.clone().into_val(&runtime.env),
            100_i128.into_val(&runtime.env),
        ],
    );
    runtime.invoke_contract(
        &splitter,
        "deposit",
        vec![
            payer.into_val(&runtime.env),
            100_i128.into_val(&runtime.env),
        ],
    );

    // Clear auths so release fails payee.requireAuth().
    runtime.env.set_auths(&[]);
    runtime.invoke_contract(&splitter, "release", vec![alice.into_val(&runtime.env)]);
}

#[test]
#[should_panic]
fn example_payment_splitter_release_when_nothing_due_fails() {
    let mut runtime = SorobanEnv::new();
    let token = deploy_token(&mut runtime);
    let admin = Address::generate(&runtime.env);
    let splitter = runtime.deploy_contract_with_args(SPLITTER_SRC, (admin, token));

    runtime.env.mock_all_auths();
    let alice = Address::generate(&runtime.env);
    runtime.invoke_contract(
        &splitter,
        "add_payee",
        vec![
            alice.clone().into_val(&runtime.env),
            100_i128.into_val(&runtime.env),
        ],
    );

    // No funds deposited yet.
    runtime.invoke_contract(&splitter, "release", vec![alice.into_val(&runtime.env)]);
}
