// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.20;

/// Stake one token and earn another over time, split by how much each user staked.
/// The admin pays for a reward period up front, so claims never exceed what was funded.
contract staking_rewards {
    address instance admin;
    address instance staking_token;
    address instance reward_token;

    int128 instance total_staked;
    // Reward per second for all stakers together. This and the per unit values are
    // multiplied by 1e12, otherwise the divisions lose small amounts.
    int128 instance reward_rate;
    uint64 instance period_end;
    uint64 instance last_update;
    // What one staked unit earned since the contract was deployed.
    int128 instance reward_per_unit;

    mapping(address => int128) persistent staked;
    // The value of `reward_per_unit` when the user was last updated.
    mapping(address => int128) persistent paid_per_unit;
    mapping(address => int128) persistent rewards;

    constructor(address admin_, address staking_token_, address reward_token_) {
        admin = admin_;
        staking_token = staking_token_;
        reward_token = reward_token_;
    }

    /// Start a reward period which pays `amount` over `duration` seconds.
    function fund(int128 amount, uint64 duration) public {
        admin.requireAuth();
        require(amount > 0, "amount must be positive");
        require(duration > 0, "duration must be positive");
        require(block.timestamp >= period_end, "reward period still running");

        reward_per_unit = current_reward_per_unit();
        reward_rate = (amount * 1e12) / int128(uint128(duration));
        last_update = block.timestamp;
        period_end = block.timestamp + duration;

        extendInstanceTtl(1000, 5000);
        transfer(reward_token, admin, address(this), amount);
    }

    function stake(address user, int128 amount) public {
        user.requireAuth();
        require(amount > 0, "amount must be positive");

        update(user);
        staked[user] += amount;
        total_staked += amount;

        transfer(staking_token, user, address(this), amount);
    }

    function withdraw(address user, int128 amount) public {
        user.requireAuth();
        require(amount > 0, "amount must be positive");
        require(amount <= staked[user], "not enough staked");

        update(user);
        staked[user] -= amount;
        total_staked -= amount;

        transfer(staking_token, address(this), user, amount);
    }

    function claim(address user) public returns (int128) {
        user.requireAuth();

        update(user);
        int128 amount = rewards[user];
        require(amount > 0, "nothing to claim");
        rewards[user] = 0;

        transfer(reward_token, address(this), user, amount);
        return amount;
    }

    /// What `user` can claim now.
    function earned(address user) public view returns (int128) {
        int128 per_unit = current_reward_per_unit() - paid_per_unit[user];
        return rewards[user] + (staked[user] * per_unit) / 1e12;
    }

    function staked_balance(address user) public view returns (int128) {
        return staked[user];
    }

    /// Store what `user` earned so far. Must run before their stake changes.
    function update(address user) internal {
        rewards[user] = earned(user);
        reward_per_unit = current_reward_per_unit();
        paid_per_unit[user] = reward_per_unit;
        last_update = reward_time();

        extendInstanceTtl(1000, 5000);
    }

    /// Rewards stop at the end of the period.
    function reward_time() internal view returns (uint64) {
        return block.timestamp < period_end ? block.timestamp : period_end;
    }

    function current_reward_per_unit() internal view returns (int128) {
        if (total_staked == 0) {
            return reward_per_unit;
        }
        int128 elapsed = int128(uint128(reward_time() - last_update));
        return reward_per_unit + (elapsed * reward_rate) / total_staked;
    }

    function transfer(address token, address from, address to, int128 amount) internal {
        bytes payload = abi.encode("transfer", from, to, amount);
        (bool ok, ) = token.call(payload);
        require(ok, "transfer failed");
    }
}
