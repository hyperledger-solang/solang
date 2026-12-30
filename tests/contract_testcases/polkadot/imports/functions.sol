function twice(uint32 value) pure returns (uint32) {
    return value * 2;
}

contract Base {
    function use_twice() public pure returns (uint32) {
        return twice(3);
    }

    function add(uint32 left, uint32 right) public pure returns (uint32) {
        return left + right;
    }
}

// ---- Expect: diagnostics ----
