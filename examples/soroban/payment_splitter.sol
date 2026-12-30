// SPDX-License-Identifier: Apache-2.0

contract PaymentSplitter {
    address public instance token;
    int128 public instance total_shares;
    int128 public instance total_received;
    int128 public instance total_released;

    mapping(address => int128) public persistent shares;
    mapping(address => int128) public persistent released;

    event PaymentDeposited(address indexed from, int128 amount);
    event PaymentReleased(address indexed to, int128 amount);

    constructor(address _token, address[] memory _payees, int128[] memory _shares) {
        require(_payees.length > 0, "no payees");
        require(_payees.length == _shares.length, "length mismatch");

        token = _token;
        int128 sum = 0;

        for (uint32 i = 0; i < uint32(_payees.length); i++) {
            address payee = _payees[i];
            int128 share = _shares[i];
            require(share > 0, "share must be positive");
            require(shares[payee] == 0, "duplicate payee");

            shares[payee] = share;
            sum += share;
        }

        total_shares = sum;
        extendInstanceTtl(100, 1000);
    }

    function deposit(address from, int128 amount) public {
        require(amount > 0, "amount must be positive");
        from.requireAuth();

        token_transfer(token, from, address(this), amount);
        total_received += amount;
        emit PaymentDeposited(from, amount);
    }

    function releasable(address payee) public view returns (int128) {
        int128 payee_shares = shares[payee];
        if (payee_shares == 0) {
            return 0;
        }
        int128 entitled = (total_received * payee_shares) / total_shares;
        return entitled - released[payee];
    }

    function release(address payee) public returns (int128) {
        require(shares[payee] > 0, "account has no shares");
        payee.requireAuth();

        int128 payment = releasable(payee);
        require(payment > 0, "account is not due payment");

        released[payee] += payment;
        total_released += payment;

        token_transfer(token, address(this), payee, payment);
        emit PaymentReleased(payee, payment);
        return payment;
    }

    function token_transfer(address _token, address from, address to, int128 amount) internal {
        bytes memory payload = abi.encode("transfer", from, to, amount);
        (bool ok,) = _token.call(payload);
        require(ok, "token transfer failed");
    }
}
