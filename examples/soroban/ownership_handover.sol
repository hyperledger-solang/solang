// SPDX-License-Identifier: Apache-2.0

pragma solidity ^0.8.20;

/// @notice A Soroban ownership handover with explicit acceptance and a ledger deadline.
contract OwnershipHandover {
    address public instance owner;
    uint32 public instance config;
    uint64 public instance proposal_id;
    uint64 public instance live_until;
    address instance nominee;

    constructor(address initial_owner) {
        owner = initial_owner;
        nominee = initial_owner;
    }

    /// @notice Replace any pending handover and return its new proposal ID.
    function propose_owner(address next_owner, uint64 deadline) public returns (uint64) {
        owner.requireAuth();
        require(deadline > block.number, "deadline must be a future ledger");

        nominee = next_owner;
        live_until = deadline;
        proposal_id += 1;
        return proposal_id;
    }

    /// @notice The nominee can accept through the deadline ledger, inclusive.
    function accept_owner(uint64 id) public {
        require(live_until != 0 && id == proposal_id, "no matching handover");
        require(block.number <= live_until, "handover expired");
        nominee.requireAuth();

        owner = nominee;
        live_until = 0;
    }

    function cancel_owner() public {
        owner.requireAuth();
        live_until = 0;
    }

    /// @notice Demonstrates which address can exercise the owner's authority.
    function set_config(uint32 value) public {
        owner.requireAuth();
        config = value;
    }
}
