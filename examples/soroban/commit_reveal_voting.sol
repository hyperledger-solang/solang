// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.20;

/// @title Commit-reveal voting, ported to Soroban idioms.
/// @notice On the EVM this pattern keys votes by msg.sender. Soroban has no
/// msg.sender, so each voter passes their own address and proves it with
/// requireAuth(), and every state variable declares its storage type.
/// Votes stay hidden during the commit phase: only a hash of
/// (choice, salt) is stored, so later voters cannot copy earlier ones.
contract CommitRevealVoting {
    address public instance admin;
    /// @notice 0 = commit phase, 1 = reveal phase, 2 = closed.
    uint64 public instance phase;
    mapping(address => uint256) public persistent commitments;
    mapping(address => bool) public persistent revealed;
    mapping(uint64 => uint64) public persistent tally;

    constructor(address admin_) {
        admin = admin_;
        phase = 0;
    }

    /// @notice The hash a voter commits to: keccak256 of the ABI-encoded
    /// choice and a secret salt only the voter knows.
    function commitment_for(uint64 choice, uint256 salt) public pure returns (bytes32) {
        return keccak256(abi.encode(choice, salt));
    }

    function commit(address voter, bytes32 commitment) public {
        voter.requireAuth();
        require(phase == 0, "not in commit phase");
        require(commitments[voter] == 0, "already committed");
        commitments[voter] = uint256(commitment);
    }

    function start_reveal() public {
        admin.requireAuth();
        require(phase == 0, "reveal already started");
        phase = 1;
    }

    function reveal(address voter, uint64 choice, uint256 salt) public {
        voter.requireAuth();
        require(phase == 1, "not in reveal phase");
        require(!revealed[voter], "already revealed");
        require(
            commitments[voter] == uint256(commitment_for(choice, salt)),
            "reveal does not match commitment"
        );
        revealed[voter] = true;
        tally[choice] += 1;
    }

    function close() public {
        admin.requireAuth();
        require(phase == 1, "not in reveal phase");
        phase = 2;
    }

    function votes_for(uint64 choice) public view returns (uint64) {
        return tally[choice];
    }
}
