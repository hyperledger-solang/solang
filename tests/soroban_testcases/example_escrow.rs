// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
use soroban_sdk::{
    testutils::{Address as _, Ledger, MockAuth, MockAuthInvoke},
    Address, FromVal, IntoVal,
};

const ESCROW_SRC: &str = include_str!("../../examples/soroban/escrow.sol");

const TOKEN_SRC: &str = r#"
contract token {
    mapping(address => int128) balances;

    function mint(address to, int128 amount) public {
        require(amount >= 0, "amount must be non-negative");
        balances[to] = balances[to] + amount;
    }

    function transfer(address from, address to, int128 amount) public {
        require(amount >= 0, "amount must be non-negative");
        require(balances[from] >= amount, "insufficient balance");
        balances[from] = balances[from] - amount;
        balances[to] = balances[to] + amount;
    }

    function balance_of(address owner) public view returns (int128) {
        return balances[owner];
    }
}
"#;

fn balance_of(runtime: &SorobanEnv, token: &Address, who: &Address) -> i128 {
    let val = runtime.invoke_contract(
        token,
        "balance_of",
        vec![who.clone().into_val(&runtime.env)],
    );
    i128::from_val(&runtime.env, &val)
}

fn get_state(runtime: &SorobanEnv, escrow: &Address) -> u32 {
    let val = runtime.invoke_contract(escrow, "get_state", vec![]);
    u32::from_val(&runtime.env, &val)
}

fn setup_escrow(
    amount: i128,
    deadline: u64,
    initial_timestamp: u64,
) -> (SorobanEnv, Address, Address, Address, Address) {
    let mut runtime = SorobanEnv::new();
    runtime.env.ledger().with_mut(|li| {
        li.timestamp = initial_timestamp;
    });

    let buyer = Address::generate(&runtime.env);
    let seller = Address::generate(&runtime.env);
    let token = runtime.deploy_contract(TOKEN_SRC);

    runtime.invoke_contract(
        &token,
        "mint",
        vec![
            buyer.clone().into_val(&runtime.env),
            1000_i128.into_val(&runtime.env),
        ],
    );

    let escrow = runtime.deploy_contract_with_args(
        ESCROW_SRC,
        (
            buyer.clone(),
            seller.clone(),
            token.clone(),
            amount,
            deadline,
        ),
    );

    (runtime, buyer, seller, token, escrow)
}

#[test]
fn example_escrow_deposit_and_release() {
    let (runtime, buyer, seller, token, escrow) = setup_escrow(500, 1000, 100);
    assert_eq!(get_state(&runtime, &escrow), 0); // Created

    runtime.env.mock_all_auths();
    runtime.invoke_contract(&escrow, "deposit", vec![]);

    assert_eq!(get_state(&runtime, &escrow), 1); // Funded
    assert_eq!(balance_of(&runtime, &token, &buyer), 500);
    assert_eq!(balance_of(&runtime, &token, &escrow), 500);

    runtime.invoke_contract(&escrow, "release", vec![]);

    assert_eq!(get_state(&runtime, &escrow), 2); // Released
    assert_eq!(balance_of(&runtime, &token, &escrow), 0);
    assert_eq!(balance_of(&runtime, &token, &seller), 500);
}

#[test]
fn example_escrow_refund_after_deadline() {
    let (runtime, buyer, _seller, token, escrow) = setup_escrow(500, 1000, 100);

    runtime.env.mock_all_auths();
    runtime.invoke_contract(&escrow, "deposit", vec![]);
    assert_eq!(balance_of(&runtime, &token, &buyer), 500);

    // Advance ledger past deadline; buyer can reclaim funds.
    runtime.env.ledger().with_mut(|li| {
        li.timestamp = 1000;
    });
    runtime.env.mock_auths(&[MockAuth {
        address: &buyer,
        invoke: &MockAuthInvoke {
            contract: &escrow,
            fn_name: "refund",
            args: soroban_sdk::vec![&runtime.env],
            sub_invokes: &[],
        },
    }]);

    runtime.invoke_contract(&escrow, "refund", vec![]);

    assert_eq!(get_state(&runtime, &escrow), 3); // Refunded
    assert_eq!(balance_of(&runtime, &token, &buyer), 1000);
    assert_eq!(balance_of(&runtime, &token, &escrow), 0);
}

#[test]
fn example_escrow_seller_can_refund_before_deadline() {
    let (runtime, buyer, seller, token, escrow) = setup_escrow(500, 1000, 100);

    runtime.env.mock_all_auths();
    runtime.invoke_contract(&escrow, "deposit", vec![]);

    runtime.env.mock_auths(&[MockAuth {
        address: &seller,
        invoke: &MockAuthInvoke {
            contract: &escrow,
            fn_name: "refund",
            args: soroban_sdk::vec![&runtime.env],
            sub_invokes: &[],
        },
    }]);

    runtime.invoke_contract(&escrow, "refund", vec![]);

    assert_eq!(get_state(&runtime, &escrow), 3); // Refunded
    assert_eq!(balance_of(&runtime, &token, &buyer), 1000);
}

#[test]
fn example_escrow_unauthorized_deposit_fails() {
    let (runtime, _buyer, _seller, _token, escrow) = setup_escrow(500, 1000, 100);

    // No auth mocked -> buyer.requireAuth() must fail.
    let err = runtime.invoke_contract_expect_error(&escrow, "deposit", vec![]);
    assert!(!err.is_empty());
    assert_eq!(get_state(&runtime, &escrow), 0); // Still Created
}

#[test]
fn example_escrow_buyer_cannot_refund_before_deadline() {
    let (runtime, buyer, _seller, _token, escrow) = setup_escrow(500, 1000, 100);

    runtime.env.mock_all_auths();
    runtime.invoke_contract(&escrow, "deposit", vec![]);

    // Before deadline, only seller can refund; buyer auth alone must fail.
    runtime.env.mock_auths(&[MockAuth {
        address: &buyer,
        invoke: &MockAuthInvoke {
            contract: &escrow,
            fn_name: "refund",
            args: soroban_sdk::vec![&runtime.env],
            sub_invokes: &[],
        },
    }]);

    let err = runtime.invoke_contract_expect_error(&escrow, "refund", vec![]);
    assert!(!err.is_empty());
    assert_eq!(get_state(&runtime, &escrow), 1); // Still Funded
}
