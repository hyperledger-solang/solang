// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.20;

/// @title PaymentSplitter
/// @notice Splits incoming Soroban token payments proportionally among payees by share.
contract PaymentSplitter {
    address instance admin;
    address instance token;
    int128 instance total_shares;
    int128 instance total_released;

    mapping(address => int128) persistent shares;
    mapping(address => int128) persistent released;

    constructor(address _admin, address _token) {
        admin = _admin;
        token = _token;
        total_shares = 0;
        total_released = 0;
    }

    function add_payee(address payee, int128 share) public {
        admin.requireAuth();
        require(share > 0, "shares must be positive");
        require(shares[payee] == 0, "payee already has shares");

        shares[payee] = share;
        total_shares += share;
    }

    function deposit(address from, int128 amount) public {
        from.requireAuth();
        require(amount > 0, "amount must be positive");
        token_transfer(token, from, address(this), amount);
    }

    function releasable(address payee) public returns (int128) {
        int128 payee_shares = shares[payee];
        if (payee_shares == 0 || total_shares == 0) {
            return 0;
        }

        int128 current_balance = token_balance(token, address(this));
        int128 total_received = current_balance + total_released;
        int128 already_released = released[payee];
        int128 entitled = (total_received * payee_shares) / total_shares;

        if (entitled <= already_released) {
            return 0;
        }
        return entitled - already_released;
    }

    function release(address payee) public returns (int128) {
        payee.requireAuth();
        require(shares[payee] > 0, "account has no shares");

        int128 payment = releasable(payee);
        require(payment > 0, "account is not due payment");

        released[payee] += payment;
        total_released += payment;
        token_transfer(token, address(this), payee, payment);
        return payment;
    }

    function get_shares(address payee) public view returns (int128) {
        return shares[payee];
    }

    function get_released(address payee) public view returns (int128) {
        return released[payee];
    }

    function get_total_shares() public view returns (int128) {
        return total_shares;
    }

    function get_total_released() public view returns (int128) {
        return total_released;
    }

    function token_transfer(address _token, address from, address to, int128 amount) internal {
        bytes memory payload = abi.encode("transfer", from, to, amount);
        (bool success, ) = _token.call(payload);
        require(success, "token transfer failed");
    }

    function token_balance(address _token, address owner) internal returns (int128) {
        bytes memory payload = abi.encode("balance", owner);
        (bool success, bytes memory returndata) = _token.call(payload);
        require(success, "token balance query failed");
        return abi.decode(returndata, (int128));
    }
}
