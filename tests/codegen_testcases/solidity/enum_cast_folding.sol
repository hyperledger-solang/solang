// RUN: --target polkadot --emit cfg

contract EnumCast {
    enum E {
        A,
        B,
        C
    }

    // BEGIN-CHECK: EnumCast::EnumCast::function::trunc
    function trunc() public pure returns (E) {
        uint32 x = 1;
        // CHECK: return enum EnumCast.E 1
        return E(x);
    }

    // BEGIN-CHECK: EnumCast::EnumCast::function::trunc_signed
    function trunc_signed() public pure returns (E) {
        int64 x = 2;
        // CHECK: return enum EnumCast.E 2
        return E(x);
    }
}
