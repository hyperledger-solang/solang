// SPDX-License-Identifier: Apache-2.0
// A token faucet with a cooldown on Soroban.
//
// Differences from the EVM version:
// - There is no msg.sender. claim() takes the user as an argument and calls requireAuth()
//   on it, so the host checks the user's signature.
// - Storage is not free forever: every ledger entry has a time-to-live (TTL) and is archived
//   when it runs out. Every claim extends the TTL of the contract instance (its settings),
//   so the faucet stays alive while people use it. An EVM contract never has to do this.
// - The faucet pays from its own token balance: when it calls token.transfer(address(this),
//   ...), the host treats the faucet contract as the authorizer of its own call.
// - The cooldown is counted in ledgers (block.number), about 5 seconds each.
pragma solidity ^0.8.20;

interface IToken {
    function transfer(address from, address to, int128 amount) external;
}

contract faucet {
    address instance admin;
    address instance token;
    int128 instance amount;
    uint64 instance cooldown;

    // The ledger from which each user may claim again.
    mapping(address => uint64) persistent nextClaim;

    event Claim(address indexed user, int128 amount);

    constructor(address _admin, address _token, int128 _amount, uint64 _cooldown) {
        admin = _admin;
        token = _token;
        amount = _amount;
        cooldown = _cooldown;
    }

    /// Send `amount` tokens to `user`, at most once per cooldown period.
    function claim(address user) public {
        user.requireAuth();
        require(block.number >= nextClaim[user], "claimed recently, try again later");

        nextClaim[user] = block.number + cooldown;
        IToken(token).transfer(address(this), user, amount);

        // Keep the contract alive while the faucet is used: when the instance TTL drops below
        // about 1 day (17280 ledgers), extend it to about 30 days (518400 ledgers).
        extendInstanceTtl(17280, 518400);

        emit Claim(user, amount);
    }

    /// Whether `user` may claim now.
    function canClaim(address user) public view returns (bool) {
        return block.number >= nextClaim[user];
    }

    /// The ledger from which `user` may claim again (0 if they never claimed).
    function nextClaimLedger(address user) public view returns (uint64) {
        return nextClaim[user];
    }

    /// Change the amount given per claim. Only the admin can do this.
    function setAmount(int128 _amount) public {
        admin.requireAuth();
        require(_amount > 0, "amount must be positive");
        amount = _amount;
    }

    function claimAmount() public view returns (int128) {
        return amount;
    }
}
