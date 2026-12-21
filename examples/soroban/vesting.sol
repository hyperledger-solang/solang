// SPDX-License-Identifier: Apache-2.0
// A single token vesting schedule, ported from the EVM idioms to Soroban.
pragma solidity ^0.8.20;

contract vesting {
    // A vesting contract has one schedule that is read on every call, so all
    // of its state fits in instance storage. On Soroban, instance storage is
    // stored with the contract instance and is the right choice for a small,
    // contract-wide set of configuration values.
    address public instance admin;
    address instance beneficiary;
    address instance token;
    int128 instance total;
    uint64 instance start;
    uint64 instance cliff;
    uint64 instance duration;
    int128 instance claimed;
    bool instance created = false;

    function create(
        address admin_,
        address beneficiary_,
        address token_,
        int128 total_,
        uint64 start_,
        uint64 cliff_,
        uint64 duration_
    ) public {
        // Soroban has no msg.sender; the admin must authorize this call
        // explicitly with requireAuth().
        admin_.requireAuth();

        require(!created, "vesting schedule already created");
        require(total_ > 0, "total must be positive");
        require(duration_ > 0, "duration must be positive");
        require(cliff_ <= duration_, "cliff longer than duration");

        admin = admin_;
        beneficiary = beneficiary_;
        token = token_;
        total = total_;
        start = start_;
        cliff = cliff_;
        duration = duration_;
        claimed = 0;
        created = true;

        // Escrow the full amount in the contract up front.
        address contract_address = address(this);
        bytes memory payload = abi.encode("transfer", admin_, contract_address, total_);
        (bool ok, ) = token_.call(payload);
        require(ok, "token transfer failed");
    }

    function releasable() public view returns (int128) {
        // block.number on Soroban is the ledger sequence number, not a
        // timestamp. All schedule bounds are therefore ledger counts.
        uint64 cliff_ledger = start + cliff;
        uint64 end_ledger = start + duration;

        int128 vested;
        if (block.number < cliff_ledger) {
            vested = 0;
        } else if (block.number >= end_ledger) {
            vested = total;
        } else {
            uint64 elapsed = block.number - start;
            vested = (total * int128(int64(elapsed))) / int128(int64(duration));
        }

        return vested - claimed;
    }

    function claim() public {
        // Only the beneficiary can claim; on EVM this would be
        // require(msg.sender == beneficiary).
        beneficiary.requireAuth();

        int128 amount = releasable();
        require(amount > 0, "nothing to claim");

        // Update the claimed amount before calling the token contract.
        claimed = claimed + amount;

        address contract_address = address(this);
        bytes memory payload = abi.encode(
            "transfer", contract_address, beneficiary, amount
        );
        (bool ok, ) = token.call(payload);
        require(ok, "token transfer failed");
    }
}
