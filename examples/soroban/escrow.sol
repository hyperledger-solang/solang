// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.20;

/// Two-party token escrow with a deadline on Soroban.
///
/// Compared to an EVM escrow:
/// - No `msg.sender` or `payable` ETH: the buyer and seller authorize actions
///   explicitly via `requireAuth()`, and funds move through a token contract.
/// - Escrow metadata uses `instance` storage so all fields share one TTL.
contract Escrow {
    enum State {
        Created,
        Funded,
        Released,
        Refunded
    }

    address public instance buyer;
    address public instance seller;
    address public instance token;
    int128 public instance amount;
    uint64 public instance deadline;
    State public instance state;

    event Deposited(address indexed from, int128 amount);
    event Released(address indexed to, int128 amount);
    event Refunded(address indexed to, int128 amount);

    constructor(
        address buyer_,
        address seller_,
        address token_,
        int128 amount_,
        uint64 deadline_
    ) {
        require(amount_ > 0, "amount must be positive");
        require(buyer_ != seller_, "buyer and seller must differ");
        buyer = buyer_;
        seller = seller_;
        token = token_;
        amount = amount_;
        deadline = deadline_;
        state = State.Created;
    }

    /// Buyer funds the escrow by transferring `amount` of `token` into this contract.
    function deposit() public {
        require(state == State.Created, "already funded or closed");
        require(block.timestamp < deadline, "deadline passed");
        buyer.requireAuth();

        transfer_token(buyer, address(this));

        state = State.Funded;
        emit Deposited(buyer, amount);
    }

    /// Buyer releases the escrowed funds to the seller.
    function release() public {
        require(state == State.Funded, "not funded");
        buyer.requireAuth();

        state = State.Released;
        transfer_token(address(this), seller);

        emit Released(seller, amount);
    }

    /// Buyer reclaims funds after the deadline has passed, or seller cancels early.
    function refund() public {
        require(state == State.Funded, "not funded");

        if (block.timestamp >= deadline) {
            buyer.requireAuth();
        } else {
            seller.requireAuth();
        }

        state = State.Refunded;
        transfer_token(address(this), buyer);

        emit Refunded(buyer, amount);
    }

    function get_state() public view returns (State) {
        return state;
    }

    function transfer_token(address from, address to) internal {
        bytes memory payload = abi.encode("transfer", from, to, amount);
        (bool success, ) = token.call(payload);
        require(success, "token transfer failed");
    }
}
