// RUN: --target soroban --emit cfg
contract C {
    // BEGIN-CHECK: C::C::function::mixed
    function mixed(uint8 b, uint32 e) public pure returns (uint256) {
        // CHECK: (zext uint256 ((arg #0) ** (arg #1)))
        return b ** e;
    }

    // BEGIN-CHECK: C::C::function::literal_base
    function literal_base(uint8 e) public pure returns (bool) {
        // CHECK: ((uint256 2 ** (arg #0)) == uint256 0)
        return 2 ** e == 0;
    }

    // BEGIN-CHECK: C::C::function::signed_base
    function signed_base(int8 b, uint8 e) public pure returns (int256) {
        // CHECK: (sext int256 ((arg #0) ** (arg #1)))
        return b ** e;
    }

    // BEGIN-CHECK: C::C::function::literal_exponent
    function literal_exponent(uint32 b) public pure returns (uint32) {
        // CHECK: ((arg #0) ** uint16 300)
        return b ** (100 + 200);
    }

    // BEGIN-CHECK: C::C::function::shifted_exponent
    function shifted_exponent(uint32 b) public pure returns (uint32) {
        // CHECK: ((arg #0) ** uint16 256)
        return b ** (1 << 8);
    }
}
