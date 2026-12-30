// SPDX-License-Identifier: Apache-2.0

contract EnglishAuction {
    address public instance seller;
    address public instance token;
    uint64 public instance end_time;
    address public instance highest_bidder;
    int128 public instance highest_bid;
    bool public instance has_bid;
    bool public instance ended;

    mapping(address => int128) public persistent pending_returns;

    event BidPlaced(address indexed bidder, int128 amount);
    event BidWithdrawn(address indexed bidder, int128 amount);
    event AuctionEnded(address indexed winner, int128 amount);

    constructor(address _seller, address _token, int128 _starting_bid, uint64 _duration) {
        require(_starting_bid >= 0, "starting bid must be non-negative");
        require(_duration > 0, "duration must be positive");

        seller = _seller;
        token = _token;
        highest_bid = _starting_bid;
        end_time = block.timestamp + _duration;
        has_bid = false;
        ended = false;
        extendInstanceTtl(100, 1000);
    }

    function bid(address bidder, int128 amount) public {
        require(!ended, "auction already ended");
        require(block.timestamp < end_time, "auction expired");
        require(amount > highest_bid, "bid too low");
        bidder.requireAuth();

        token_transfer(token, bidder, address(this), amount);

        if (has_bid) {
            pending_returns[highest_bidder] += highest_bid;
        }

        highest_bidder = bidder;
        highest_bid = amount;
        has_bid = true;
        emit BidPlaced(bidder, amount);
    }

    function withdraw(address bidder) public returns (int128) {
        bidder.requireAuth();

        int128 amount = pending_returns[bidder];
        require(amount > 0, "nothing to withdraw");

        pending_returns[bidder] = 0;
        token_transfer(token, address(this), bidder, amount);
        emit BidWithdrawn(bidder, amount);
        return amount;
    }

    function end() public {
        require(!ended, "auction already ended");
        require(block.timestamp >= end_time, "auction still active");
        seller.requireAuth();

        ended = true;
        if (has_bid) {
            token_transfer(token, address(this), seller, highest_bid);
            emit AuctionEnded(highest_bidder, highest_bid);
        } else {
            emit AuctionEnded(seller, 0);
        }
    }

    function token_transfer(address _token, address from, address to, int128 amount) internal {
        bytes memory payload = abi.encode("transfer", from, to, amount);
        (bool ok,) = _token.call(payload);
        require(ok, "token transfer failed");
    }
}
