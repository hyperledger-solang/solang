// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.20;

/// Dutch auction for one lot of tokens. The price falls in a straight line from
/// `start_price` to `end_price`, and the first buyer who accepts it takes the lot.
///
/// The contract runs a single auction, so the lot cannot be swapped for another one
/// between the moment a buyer looks at it and the moment they buy.
contract dutch_auction {
    address instance seller;
    address instance lot_token;
    address instance pay_token;
    int128 instance lot_amount;
    int128 instance start_price;
    int128 instance end_price;
    uint64 instance start_time;
    uint64 instance duration;
    bool instance started = false;
    bool instance open = false;

    /// Open the auction and move the lot into this contract. This works once, and whoever
    /// authorizes it is the seller.
    function start(
        address seller_,
        address lot_token_,
        address pay_token_,
        int128 lot_amount_,
        int128 start_price_,
        int128 end_price_,
        uint64 duration_
    ) public {
        require(!started, "auction was already started");
        require(lot_amount_ > 0, "lot must not be empty");
        require(end_price_ > 0, "end price must be positive");
        require(start_price_ >= end_price_, "price cannot rise");
        require(duration_ > 0, "duration must be positive");
        seller_.requireAuth();

        seller = seller_;
        lot_token = lot_token_;
        pay_token = pay_token_;
        lot_amount = lot_amount_;
        start_price = start_price_;
        end_price = end_price_;
        start_time = block.timestamp;
        duration = duration_;
        started = true;
        open = true;

        token_transfer(lot_token_, seller_, address(this), lot_amount_);
    }

    /// Price of the whole lot right now. After `duration` it stays at `end_price`.
    function price() public view returns (int128) {
        require(open, "auction is not open");
        uint64 elapsed = block.timestamp - start_time;
        if (elapsed >= duration) {
            return end_price;
        }
        int128 drop = start_price - end_price;
        return start_price - (drop * int128(uint128(elapsed))) / int128(uint128(duration));
    }

    /// Buy the lot at the current price, but never for more than `max_price`.
    function buy(address buyer, int128 max_price) public returns (int128) {
        buyer.requireAuth();
        int128 current = price();
        require(current <= max_price, "price is above the limit");
        open = false;

        // The buyer's signature covers this transfer too: it is a sub-invocation of
        // `buy`, so no separate `approve` transaction is needed.
        token_transfer(pay_token, buyer, seller, current);
        token_transfer(lot_token, address(this), buyer, lot_amount);
        return current;
    }

    /// Close an unsold auction and return the lot. Only the seller can do this.
    function cancel() public {
        require(open, "auction is not open");
        seller.requireAuth();
        open = false;
        token_transfer(lot_token, address(this), seller, lot_amount);
    }

    function token_transfer(address token, address from, address to, int128 amount) internal {
        bytes memory payload = abi.encode("transfer", from, to, amount);
        (bool ok, ) = token.call(payload);
        require(ok, "transfer failed");
    }
}
