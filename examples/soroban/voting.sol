// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.20;

/// Simple one-vote-per-address voting contract on Soroban.
///
/// Compared to an EVM voting contract:
/// - No `msg.sender`: `admin.requireAuth()` gates proposal creation and
///   `voter.requireAuth()` authorizes each ballot.
/// - Contract config uses `instance` storage; per-proposal tallies and voter
///   records use `persistent` storage.
contract Voting {
    address public instance admin;
    uint64 public instance deadline;
    uint32 public instance proposal_count;

    mapping(uint32 => uint64) persistent votes;
    mapping(address => bool) persistent has_voted;

    event ProposalAdded(uint32 indexed proposal_id);
    event VoteCast(address indexed voter, uint32 indexed proposal_id);

    constructor(address admin_, uint64 deadline_) {
        admin = admin_;
        deadline = deadline_;
        proposal_count = 0;
    }

    /// Admin registers a new proposal and returns its 0-based id.
    function add_proposal() public returns (uint32) {
        admin.requireAuth();
        require(block.timestamp < deadline, "voting closed");

        uint32 id = proposal_count;
        proposal_count = id + 1;
        emit ProposalAdded(id);
        return id;
    }

    /// Cast a single vote for `proposal_id` before the deadline.
    function vote(address voter, uint32 proposal_id) public {
        voter.requireAuth();
        require(block.timestamp < deadline, "voting closed");
        require(proposal_id < proposal_count, "invalid proposal");
        require(!has_voted[voter], "already voted");

        has_voted[voter] = true;
        votes[proposal_id] = votes[proposal_id] + 1;
        emit VoteCast(voter, proposal_id);
    }

    function get_votes(uint32 proposal_id) public view returns (uint64) {
        require(proposal_id < proposal_count, "invalid proposal");
        return votes[proposal_id];
    }

    function voted(address voter) public view returns (bool) {
        return has_voted[voter];
    }
}
