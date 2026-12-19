// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.20;

/// @title Allowlist with an admin role, ported to Soroban idioms.
/// @notice On the EVM this pattern uses msg.sender + onlyOwner. Soroban has
/// no msg.sender, so the admin proves identity with requireAuth() instead,
/// and every state variable declares its storage type explicitly.
contract Allowlist {
    address public instance admin;
    mapping(address => bool) public persistent allowed;
    uint64 public instance member_count;

    constructor(address admin_) {
        admin = admin_;
    }

    function add(address account) public {
        admin.requireAuth();
        if (!allowed[account]) {
            allowed[account] = true;
            member_count += 1;
        }
    }

    function remove(address account) public {
        admin.requireAuth();
        if (allowed[account]) {
            allowed[account] = false;
            member_count -= 1;
        }
    }

    function is_allowed(address account) public view returns (bool) {
        return allowed[account];
    }

    /// @notice Example gated action: only allowlisted callers may check in,
    /// and they must authorize the call themselves.
    function check_in(address caller) public view returns (bool) {
        caller.requireAuth();
        require(allowed[caller], "not on the allowlist");
        return true;
    }
}
