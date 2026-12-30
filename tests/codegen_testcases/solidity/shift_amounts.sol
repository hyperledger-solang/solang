// RUN: --target soroban --emit cfg
contract C {
    // BEGIN-CHECK: C::C::function::signed_value__int256_uint8
    function signed_value(int256 v, uint8 s) public pure returns (int256) {
        // CHECK: return ((arg #0) >> (zext int256 (arg #1)))
        return v >> s;
    }

    // BEGIN-CHECK: C::C::function::wide_amount__uint32_uint64
    function wide_amount(uint32 v, uint64 s) public pure returns (uint32) {
        // CHECK: return ((arg #0) << (arg #1))
        return v << s;
    }

    // BEGIN-CHECK: C::C::function::wide_amount_assign__uint32_uint64
    function wide_amount_assign(uint32 v, uint64 s) public pure returns (uint32) {
        // CHECK: ty:uint32 %v = ((arg #0) >> (arg #1))
        v >>= s;
        return v;
    }
}
