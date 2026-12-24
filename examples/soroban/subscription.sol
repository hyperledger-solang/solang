// SPDX-License-Identifier: Apache-2.0
pragma solidity ^0.8.20;

/// Recurring payments: a subscriber pays a fixed price once per period.
///
/// Before subscribing, the subscriber approves this contract on the payment token
/// (see `approve` in token.sol). They can stop at any time with `cancel`, or by
/// lowering that allowance.
contract subscription {
    address instance merchant;
    address instance token;
    int128 instance price;
    uint64 instance period;

    // Time from which the next payment can be taken. Zero means "not subscribed".
    // Each subscriber gets a separate persistent entry, so the contract instance does
    // not grow with the number of subscribers. A persistent entry whose TTL runs out is
    // archived and can be restored; it does not silently become zero.
    mapping(address => uint64) persistent next_payment;

    constructor(address merchant_, address token_, int128 price_, uint64 period_) {
        require(price_ > 0, "price must be positive");
        require(period_ > 0, "period must be positive");
        merchant = merchant_;
        token = token_;
        price = price_;
        period = period_;
    }

    /// Start a subscription and pay for the first period.
    function subscribe(address subscriber) public {
        subscriber.requireAuth();
        require(next_payment[subscriber] == 0, "already subscribed");
        collect(subscriber);
    }

    /// Take the payment that is due. Anyone can call this, because the caller chooses
    /// neither the amount, nor the receiver, nor the time.
    function charge(address subscriber) public {
        uint64 due = next_payment[subscriber];
        require(due != 0, "not subscribed");
        require(block.timestamp >= due, "payment is not due yet");
        collect(subscriber);
    }

    /// Stop future payments. Only the subscriber can do this.
    function cancel(address subscriber) public {
        subscriber.requireAuth();
        require(next_payment[subscriber] != 0, "not subscribed");
        next_payment[subscriber] = 0;
    }

    function next_payment_at(address subscriber) public view returns (uint64) {
        return next_payment[subscriber];
    }

    function collect(address subscriber) internal {
        // Count from now rather than from the previous due date: if nobody called
        // `charge` for a while, the subscriber is not billed for the missed periods.
        next_payment[subscriber] = block.timestamp + period;

        // Keep the terms and the code alive while payments are being made: extend to
        // about 120 days once less than 30 are left, at 5 seconds per ledger.
        extendInstanceTtl(518400, 2073600);

        // This contract is the spender. The host accepts a contract as authorized for
        // the calls it makes itself, so the subscriber does not have to sign here.
        bytes memory payload = abi.encode(
            "transfer_from",
            address(this),
            subscriber,
            merchant,
            price
        );
        (bool ok, ) = token.call(payload);
        require(ok, "payment failed");
    }
}
