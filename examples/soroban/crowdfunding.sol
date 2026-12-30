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
