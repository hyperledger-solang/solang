abstract contract Owned {
    address public owner;

    constructor(address o) {
        owner = o;
    }
}

contract Shop is Owned {
    uint32 public price;

    modifier check_price(uint32 p) {
        require(p >= 50, "price too low");
        _;
    }

    constructor(address o, uint32 p) check_price(p) Owned(o) {
        price = p;
    }

    function set_price(uint32 p) public check_price(p) {
        price = p;
    }
}
