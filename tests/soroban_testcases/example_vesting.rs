// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
use soroban_sdk::testutils::{Address as _, Ledger};
use soroban_sdk::{Address, FromVal, IntoVal};

const TOKEN_SRC: &str = r#"
contract token {
    address public admin;
    mapping(address => int128) public balances;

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

const VESTING_SRC: &str = include_str!("../../examples/soroban/vesting.sol");

const ADMIN_FUNDS: i128 = 10_000;
const TOTAL: i128 = 1_000;
const START: u64 = 100;
const CLIFF: u64 = 100;
const DURATION: u64 = 400;

// Ledger sequence numbers used by the tests. The schedule starts at ledger
// 100, has a cliff at ledger 200, and fully vests at ledger 500.
const BEFORE_CLIFF_LEDGER: u32 = 199;
const MIDWAY_LEDGER: u32 = 300;
const END_LEDGER: u32 = 500;

struct Fixture {
    runtime: SorobanEnv,
    token: Address,
    vesting: Address,
    admin: Address,
    beneficiary: Address,
}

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

fn balance(runtime: &SorobanEnv, token: &Address, owner: &Address) -> i128 {
    let val = runtime.invoke_contract(token, "balance", vec![owner.clone().into_val(&runtime.env)]);
    i128::from_val(&runtime.env, &val)
}

fn releasable(runtime: &SorobanEnv, vesting: &Address) -> i128 {
    let val = runtime.invoke_contract(vesting, "releasable", vec![]);
    i128::from_val(&runtime.env, &val)
}

fn setup() -> Fixture {
    let mut runtime = SorobanEnv::new();
    runtime.env.mock_all_auths();

    let token = deploy_token(&mut runtime);
    let vesting = runtime.deploy_contract(VESTING_SRC);
    let admin = Address::generate(&runtime.env);
    let beneficiary = Address::generate(&runtime.env);

    mint(&runtime, &token, &admin, ADMIN_FUNDS);

    runtime.invoke_contract(
        &vesting,
        "create",
        vec![
            admin.clone().into_val(&runtime.env),
            beneficiary.clone().into_val(&runtime.env),
            token.clone().into_val(&runtime.env),
            TOTAL.into_val(&runtime.env),
            START.into_val(&runtime.env),
            CLIFF.into_val(&runtime.env),
            DURATION.into_val(&runtime.env),
        ],
    );

    Fixture {
        runtime,
        token,
        vesting,
        admin,
        beneficiary,
    }
}

#[test]
fn example_vesting_create_funds_contract() {
    let fixture = setup();

    assert_eq!(
        balance(&fixture.runtime, &fixture.token, &fixture.admin),
        ADMIN_FUNDS - TOTAL
    );
    assert_eq!(
        balance(&fixture.runtime, &fixture.token, &fixture.vesting),
        TOTAL
    );
}

#[test]
fn example_vesting_before_cliff_nothing_releasable() {
    let fixture = setup();
    fixture
        .runtime
        .env
        .ledger()
        .set_sequence_number(BEFORE_CLIFF_LEDGER);

    assert_eq!(releasable(&fixture.runtime, &fixture.vesting), 0);

    let logs = fixture
        .runtime
        .invoke_contract_expect_error(&fixture.vesting, "claim", vec![]);
    assert!(
        logs.iter()
            .any(|entry| entry.contains("require condition failed")),
        "expected the claim to be rejected, got logs: {logs:?}"
    );
    assert_eq!(
        balance(&fixture.runtime, &fixture.token, &fixture.beneficiary),
        0
    );
    assert_eq!(
        balance(&fixture.runtime, &fixture.token, &fixture.vesting),
        TOTAL
    );
}

#[test]
fn example_vesting_claim_midway_pays_proportional_amount() {
    let fixture = setup();
    fixture
        .runtime
        .env
        .ledger()
        .set_sequence_number(MIDWAY_LEDGER);

    // 1000 * (300 - 100) / 400 = 500.
    assert_eq!(releasable(&fixture.runtime, &fixture.vesting), 500);

    fixture
        .runtime
        .invoke_contract(&fixture.vesting, "claim", vec![]);

    assert_eq!(
        balance(&fixture.runtime, &fixture.token, &fixture.beneficiary),
        500
    );
    assert_eq!(
        balance(&fixture.runtime, &fixture.token, &fixture.vesting),
        500
    );
    assert_eq!(releasable(&fixture.runtime, &fixture.vesting), 0);
}

#[test]
fn example_vesting_claim_after_end_pays_remaining_once() {
    let fixture = setup();
    fixture
        .runtime
        .env
        .ledger()
        .set_sequence_number(MIDWAY_LEDGER);
    fixture
        .runtime
        .invoke_contract(&fixture.vesting, "claim", vec![]);
    assert_eq!(
        balance(&fixture.runtime, &fixture.token, &fixture.beneficiary),
        500
    );

    fixture.runtime.env.ledger().set_sequence_number(END_LEDGER);
    assert_eq!(releasable(&fixture.runtime, &fixture.vesting), 500);

    fixture
        .runtime
        .invoke_contract(&fixture.vesting, "claim", vec![]);
    assert_eq!(
        balance(&fixture.runtime, &fixture.token, &fixture.beneficiary),
        TOTAL
    );
    assert_eq!(
        balance(&fixture.runtime, &fixture.token, &fixture.vesting),
        0
    );
    assert_eq!(releasable(&fixture.runtime, &fixture.vesting), 0);

    // No further payment is possible once the full amount has been claimed.
    let logs = fixture
        .runtime
        .invoke_contract_expect_error(&fixture.vesting, "claim", vec![]);
    assert!(
        logs.iter()
            .any(|entry| entry.contains("require condition failed")),
        "expected the claim to be rejected, got logs: {logs:?}"
    );
    assert_eq!(
        balance(&fixture.runtime, &fixture.token, &fixture.beneficiary),
        TOTAL
    );
}

#[test]
fn example_vesting_claim_requires_beneficiary_auth() {
    let fixture = setup();
    fixture
        .runtime
        .env
        .ledger()
        .set_sequence_number(MIDWAY_LEDGER);

    // setup() mocked all auths; clearing them disables the mock so the claim
    // runs without the beneficiary's authorization.
    fixture.runtime.env.set_auths(&[]);

    let logs = fixture
        .runtime
        .invoke_contract_expect_error(&fixture.vesting, "claim", vec![]);
    assert!(
        logs.iter()
            .any(|entry| entry.to_lowercase().contains("auth")),
        "expected an authorization failure, got logs: {logs:?}"
    );

    assert_eq!(
        balance(&fixture.runtime, &fixture.token, &fixture.beneficiary),
        0
    );
    assert_eq!(
        balance(&fixture.runtime, &fixture.token, &fixture.vesting),
        TOTAL
    );
    assert_eq!(releasable(&fixture.runtime, &fixture.vesting), 500);
}
