// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.20;

/// @title EnglishAuction
/// @notice Timed English auction with pull-over-push outbid refunds on Soroban.
contract EnglishAuction {
    address instance seller;
    address instance token;
    uint64 instance end_time;
    int128 instance highest_bid;
    address instance highest_bidder;
    bool instance has_bid = false;
    bool instance ended = false;

    mapping(address => int128) persistent pending_returns;

    constructor(address _seller, address _token, int128 starting_bid, uint64 duration) {
        require(starting_bid > 0, "starting bid must be positive");
        require(duration > 0, "duration must be positive");

        seller = _seller;
        token = _token;
        highest_bid = starting_bid;
        end_time = block.timestamp + duration;
    }

    function bid(address bidder, int128 amount) public {
        bidder.requireAuth();
        require(!ended, "auction already ended");
        require(block.timestamp < end_time, "auction expired");
        require(amount > highest_bid, "bid too low");

        token_transfer(token, bidder, address(this), amount);

        if (has_bid) {
            pending_returns[highest_bidder] += highest_bid;
        }
        highest_bidder = bidder;
        highest_bid = amount;
        has_bid = true;
    }

    function withdraw(address bidder) public returns (int128) {
        bidder.requireAuth();
        int128 amount = pending_returns[bidder];
        require(amount > 0, "nothing to withdraw");

        pending_returns[bidder] = 0;
        token_transfer(token, address(this), bidder, amount);
        return amount;
    }

    function end_auction() public {
        seller.requireAuth();
        require(!ended, "auction already ended");
        require(block.timestamp >= end_time, "auction still active");

        ended = true;
        if (has_bid) {
            token_transfer(token, address(this), seller, highest_bid);
        }
    }

    function get_highest_bid() public view returns (int128) {
        return highest_bid;
    }

    function get_highest_bidder() public view returns (address) {
        require(has_bid, "no bids yet");
        return highest_bidder;
    }

    function get_pending_return(address bidder) public view returns (int128) {
        return pending_returns[bidder];
    }

    function get_end_time() public view returns (uint64) {
        return end_time;
    }

    function is_ended() public view returns (bool) {
        return ended;
    }

    function token_transfer(address _token, address from, address to, int128 amount) internal {
        bytes memory payload = abi.encode("transfer", from, to, amount);
        (bool success, ) = _token.call(payload);
        require(success, "token transfer failed");
    }
}
