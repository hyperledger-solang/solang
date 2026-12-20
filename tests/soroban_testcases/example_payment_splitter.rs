// SPDX-License-Identifier: Apache-2.0

use crate::{compile_soroban, SorobanEnv};
use solang_parser::diagnostics::Level;
use soroban_sdk::{
    testutils::Address as _, Address, FromVal, IntoVal, Symbol, Val, Vec as SorobanVec,
};

const PAYMENT_SPLITTER_SRC: &str = include_str!("../../examples/soroban/payment_splitter.sol");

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
    let admin = Address::generate(&runtime.env);
    let payer = Address::generate(&runtime.env);
    let alice = Address::generate(&runtime.env);
    let bob = Address::generate(&runtime.env);

    let token = runtime.deploy_contract_with_args(TOKEN_SRC, (admin,));

    let mut payees = SorobanVec::new(&runtime.env);
    payees.push_back(alice.clone());
    payees.push_back(bob.clone());

    let mut shares = SorobanVec::new(&runtime.env);
    shares.push_back(3i128);
    shares.push_back(1i128);

    let splitter =
        runtime.deploy_contract_with_args(PAYMENT_SPLITTER_SRC, (token.clone(), payees, shares));

    (runtime, token, splitter, payer, alice, bob)
}

fn balance(runtime: &SorobanEnv, token: &Address, owner: &Address) -> i128 {
    let val = runtime.invoke_contract(token, "balance", vec![owner.clone().into_val(&runtime.env)]);
    i128::from_val(&runtime.env, &val)
}

#[test]
fn example_payment_splitter_compiles_without_warnings() {
    let ns = compile_soroban(PAYMENT_SPLITTER_SRC);
    let issues: Vec<_> = ns
        .diagnostics
        .iter()
        .filter(|d| matches!(d.level, Level::Error | Level::Warning))
        .collect();
    assert!(issues.is_empty(), "unexpected diagnostics: {issues:?}");
}

#[test]
fn example_payment_splitter_deposit_and_release() {
    let (runtime, token, splitter, payer, alice, bob) = setup();
    let env = &runtime.env;
    env.mock_all_auths();

    runtime.invoke_contract(
        &token,
        "mint",
        vec![payer.clone().into_val(env), 1000i128.into_val(env)],
    );

    // First deposit: 400 (Alice 3/4 = 300, Bob 1/4 = 100)
    runtime.invoke_contract(
        &splitter,
        "deposit",
        vec![payer.clone().into_val(env), 400i128.into_val(env)],
    );

    let alice_due = i128::from_val(
        env,
        &runtime.invoke_contract(&splitter, "releasable", vec![alice.clone().into_val(env)]),
    );
    let bob_due = i128::from_val(
        env,
        &runtime.invoke_contract(&splitter, "releasable", vec![bob.clone().into_val(env)]),
    );
    assert_eq!(alice_due, 300);
    assert_eq!(bob_due, 100);

    let alice_paid = i128::from_val(
        env,
        &runtime.invoke_contract(&splitter, "release", vec![alice.clone().into_val(env)]),
    );
    assert_eq!(alice_paid, 300);
    assert_eq!(balance(&runtime, &token, &alice), 300);

    // Second deposit: 400 (Alice due +300, Bob due 100 + 100 = 200)
    runtime.invoke_contract(
        &splitter,
        "deposit",
        vec![payer.clone().into_val(env), 400i128.into_val(env)],
    );

    let bob_paid = i128::from_val(
        env,
        &runtime.invoke_contract(&splitter, "release", vec![bob.clone().into_val(env)]),
    );
    assert_eq!(bob_paid, 200);
    assert_eq!(balance(&runtime, &token, &bob), 200);

    let alice_paid_2 = i128::from_val(
        env,
        &runtime.invoke_contract(&splitter, "release", vec![alice.clone().into_val(env)]),
    );
    assert_eq!(alice_paid_2, 300);
    assert_eq!(balance(&runtime, &token, &alice), 600);
}

#[test]
fn example_payment_splitter_rejects_unauthorized_release() {
    let (runtime, token, splitter, payer, alice, _bob) = setup();
    let env = &runtime.env;

    env.mock_all_auths();
    runtime.invoke_contract(
        &token,
        "mint",
        vec![payer.clone().into_val(env), 400i128.into_val(env)],
    );
    runtime.invoke_contract(
        &splitter,
        "deposit",
        vec![payer.clone().into_val(env), 400i128.into_val(env)],
    );

    // Clear mocked auths: release without Alice's authorization must fail.
    env.set_auths(&[]);
    let mut args = SorobanVec::new(env);
    args.push_back(alice.into_val(env));
    let res = env.try_invoke_contract::<Val, soroban_sdk::Error>(
        &splitter,
        &Symbol::new(env, "release"),
        args,
    );
    assert!(res.is_err(), "expected release without auth to fail");
}

#[test]
fn example_payment_splitter_rejects_release_when_nothing_due() {
    let (runtime, _token, splitter, _payer, alice, _bob) = setup();
    let env = &runtime.env;
    env.mock_all_auths();

    let mut args = SorobanVec::new(env);
    args.push_back(alice.into_val(env));
    let res = env.try_invoke_contract::<Val, soroban_sdk::Error>(
        &splitter,
        &Symbol::new(env, "release"),
        args,
    );
    assert!(res.is_err(), "expected release with 0 due to revert");
}
