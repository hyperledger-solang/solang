contract C {
    function name_only() public {
        // this has no effect
        A.first;
        L.second;
    }

    function selector() public returns (bytes4) {
        return A.first.selector;
    }
}

contract A {
    // calls itself
    function first(uint32 value) public pure returns (uint32) {
        return value == 0 ? 0 : first(value - 1);
    }

    function second(uint32 value) internal pure returns (uint32) {
        return value + 1;
    }
}

library L {
    function second(uint32 value) internal pure returns (uint32) {
        return value + 2;
    }
}

// ---- Expect: diagnostics ----
// warning: 2:5-32: function can be declared 'pure'
// warning: 8:5-48: function can be declared 'pure'
