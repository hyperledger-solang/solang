// SPDX-License-Identifier: Apache-2.0
//
// Tests for examples/soroban/crowdfunding.sol. The contract source is
// embedded verbatim below (same pattern as example_pause.rs); keep the
// two in sync when editing the example.

use crate::SorobanEnv;
use soroban_sdk::{testutils::Address as _, testutils::Ledger, Address, FromVal, IntoVal, Val};

// Minimal token with the same transfer(from, to, amount) surface and
// requireAuth behaviour as examples/soroban/token.sol.
const TOKEN_SRC: &str = r#"
contract token {
    mapping(address => int128) public balances;

    function mint(address to, int128 amount) public {
        require(amount >= 0, "amount must be non-negative");
        balances[to] = balances[to] + amount;
    }

    function transfer(address from, address to, int128 amount) public {
        require(amount >= 0, "amount must be non-negative");
        from.requireAuth();
        require(balances[from] >= amount, "insufficient balance");
        balances[from] = balances[from] - amount;
        balances[to] = balances[to] + amount;
    }

    function balance(address owner) public view returns (int128) {
        return balances[owner];
    }
}
"#;

const CROWDFUNDING_SRC: &str = r#"
// SPDX-License-Identifier: Apache-2.0
// Crowdfunding with refund, ported to Solidity for the Soroban target.
//
// One campaign per contract instance: contributors send a Soroban token
// (tokens are contracts on Soroban, there is no native coin balance inside
// a contract) before the deadline. If the goal is reached, the creator
// claims the total. If the deadline passes below the goal, every
// contributor pulls their own refund back.
//
// Soroban idioms used here, compared to EVM Solidity:
//   - No msg.sender: the acting address is an explicit parameter and is
//     authenticated with `addr.requireAuth()`.
//   - No payable / msg.value: funds move through the token contract's
//     `transfer(from, to, amount)` via a cross-contract call.
//   - Campaign state lives in instance storage; per-contributor amounts
//     live in a mapping (persistent entries).
pragma solidity ^0.8.20;

contract crowdfunding {
    // Campaign configuration, fixed at deployment.
    address public instance creator;
    address public instance token;
    int128 public instance goal;
    uint64 public instance deadline;

    // Campaign progress.
    int128 public instance raised;
    bool public instance claimed;

    // Amount each contributor can reclaim if the campaign fails.
    mapping(address => int128) persistent contributions;

    event Contributed(address indexed from, int128 amount);
    event Claimed(int128 amount);
    event Refunded(address indexed from, int128 amount);

    constructor(
        address creator_,
        address token_,
        int128 goal_,
        uint64 deadline_
    ) {
        require(goal_ > 0, "goal must be positive");
        require(deadline_ > block.timestamp, "deadline in the past");
        creator = creator_;
        token = token_;
        goal = goal_;
        deadline = deadline_;
        raised = 0;
        claimed = false;
    }

    /// Contribute `amount` of the campaign token. The contributor must
    /// authorize the call; that same authorization covers the token
    /// transfer out of their account.
    function contribute(address from, int128 amount) public {
        require(amount > 0, "amount must be positive");
        require(block.timestamp < deadline, "campaign ended");
        require(!claimed, "already claimed");
        from.requireAuth();

        contributions[from] += amount;
        raised += amount;
        token_transfer(from, address(this), amount);
        emit Contributed(from, amount);
    }

    /// Creator withdraws everything once the goal is reached. Can be
    /// called before the deadline; contributions stop afterwards.
    function claim() public {
        creator.requireAuth();
        require(raised >= goal, "goal not reached");
        require(!claimed, "already claimed");

        claimed = true;
        int128 amount = raised;
        token_transfer(address(this), creator, amount);
        emit Claimed(amount);
    }

    /// After a failed campaign (deadline passed, goal missed), each
    /// contributor reclaims exactly what they put in. Refunds are
    /// pull-based so one bad receiver cannot block the others.
    function refund(address from) public {
        from.requireAuth();
        require(block.timestamp >= deadline, "campaign still open");
        require(raised < goal, "goal reached, no refunds");

        int128 amount = contributions[from];
        require(amount > 0, "nothing to refund");

        contributions[from] = 0;
        raised -= amount;
        token_transfer(address(this), from, amount);
        emit Refunded(from, amount);
    }

    function contribution_of(address from) public view returns (int128) {
        return contributions[from];
    }

    function goal_reached() public view returns (bool) {
        return raised >= goal;
    }

    /// Instance storage expires with the contract instance TTL; anyone
    /// can extend it so a long campaign does not get archived mid-flight.
    function bump_ttl() public view returns (int64) {
        require(!claimed, "already claimed");
        return extendInstanceTtl(1000, 10000);
    }

    function token_transfer(address from, address to, int128 amount) internal {
        bytes memory payload = abi.encode("transfer", from, to, amount);
        (bool success, ) = token.call(payload);
        require(success, "token transfer failed");
    }
}
"#;

fn deploy_campaign(
    runtime: &mut SorobanEnv,
    creator: &Address,
    token: &Address,
    goal: i128,
    deadline: u64,
) -> Address {
    runtime.deploy_contract_with_args(
        CROWDFUNDING_SRC,
        (
            creator.clone(),
            token.clone(),
            goal.into_val(&runtime.env),
            deadline.into_val(&runtime.env),
        ),
    )
}

fn mint(runtime: &SorobanEnv, token: &Address, to: &Address, amount: i128) {
    runtime.invoke_contract(
        token,
        "mint",
        vec![to.clone().into_val(&runtime.env), amount.into_val(&runtime.env)],
    );
}

fn balance(runtime: &SorobanEnv, token: &Address, owner: &Address) -> i128 {
    let out: Val = runtime.invoke_contract(
        token,
        "balance",
        vec![owner.clone().into_val(&runtime.env)],
    );
    FromVal::from_val(&runtime.env, &out)
}

fn contribute(runtime: &SorobanEnv, campaign: &Address, from: &Address, amount: i128) {
    runtime.invoke_contract(
        campaign,
        "contribute",
        vec![from.clone().into_val(&runtime.env), amount.into_val(&runtime.env)],
    );
}

#[test]
fn example_crowdfunding_goal_reached_creator_claims() {
    let mut runtime = SorobanEnv::new();
    runtime.env.mock_all_auths();
    runtime.env.ledger().set_timestamp(100);

    let token = runtime.deploy_contract(TOKEN_SRC);
    let creator = Address::generate(&runtime.env);
    let alice = Address::generate(&runtime.env);
    let bob = Address::generate(&runtime.env);
    let campaign = deploy_campaign(&mut runtime, &creator, &token, 1_000, 1_000);

    mint(&runtime, &token, &alice, 600);
    mint(&runtime, &token, &bob, 600);
    contribute(&runtime, &campaign, &alice, 600);
    contribute(&runtime, &campaign, &bob, 500);

    assert_eq!(balance(&runtime, &token, &campaign), 1_100);

    runtime.invoke_contract(&campaign, "claim", vec![]);
    assert_eq!(balance(&runtime, &token, &creator), 1_100);
    assert_eq!(balance(&runtime, &token, &campaign), 0);

    // A second claim must fail: funds are gone and `claimed` is set.
    runtime.invoke_contract_expect_error(&campaign, "claim", vec![]);
    assert_eq!(balance(&runtime, &token, &creator), 1_100);
}

#[test]
fn example_crowdfunding_goal_missed_contributors_refund() {
    let mut runtime = SorobanEnv::new();
    runtime.env.mock_all_auths();
    runtime.env.ledger().set_timestamp(100);

    let token = runtime.deploy_contract(TOKEN_SRC);
    let creator = Address::generate(&runtime.env);
    let alice = Address::generate(&runtime.env);
    let campaign = deploy_campaign(&mut runtime, &creator, &token, 1_000, 1_000);

    mint(&runtime, &token, &alice, 1_000);
    contribute(&runtime, &campaign, &alice, 300);
    assert_eq!(balance(&runtime, &token, &alice), 700);

    // Too early to refund, and the goal is not reached so claim fails too.
    runtime.invoke_contract_expect_error(
        &campaign,
        "refund",
        vec![alice.clone().into_val(&runtime.env)],
    );
    runtime.invoke_contract_expect_error(&campaign, "claim", vec![]);

    runtime.env.ledger().set_timestamp(1_000);
    runtime.invoke_contract(
        &campaign,
        "refund",
        vec![alice.clone().into_val(&runtime.env)],
    );
    assert_eq!(balance(&runtime, &token, &alice), 1_000);
    assert_eq!(balance(&runtime, &token, &campaign), 0);

    // Nothing left to refund a second time.
    runtime.invoke_contract_expect_error(
        &campaign,
        "refund",
        vec![alice.clone().into_val(&runtime.env)],
    );
}

#[test]
fn example_crowdfunding_contribute_requires_auth() {
    let mut runtime = SorobanEnv::new();
    // Deliberately no mock_all_auths(): nobody has authorized anything,
    // so contribute() must fail at `from.requireAuth()`.
    runtime.env.ledger().set_timestamp(100);

    let token = runtime.deploy_contract(TOKEN_SRC);
    let creator = Address::generate(&runtime.env);
    let alice = Address::generate(&runtime.env);
    let campaign = deploy_campaign(&mut runtime, &creator, &token, 1_000, 1_000);

    mint(&runtime, &token, &alice, 1_000);
    runtime.invoke_contract_expect_error(
        &campaign,
        "contribute",
        vec![alice.clone().into_val(&runtime.env), 300_i128.into_val(&runtime.env)],
    );

    // State is untouched: no contribution recorded, no tokens moved.
    let raised: Val = runtime.invoke_contract(&campaign, "raised", vec![]);
    assert_eq!(i128::from_val(&runtime.env, &raised), 0);
    assert_eq!(balance(&runtime, &token, &alice), 1_000);
    assert_eq!(balance(&runtime, &token, &campaign), 0);
}
