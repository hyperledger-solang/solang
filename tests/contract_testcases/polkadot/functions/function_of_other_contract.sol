contract D {
    function call_pointer() public returns (uint32) {
        function(uint32) internal pure returns (uint32) pointer = A.first;
        return pointer(4);
    }

    function pass_pointer() public returns (uint32) {
        return call(A.second);
    }

    function call(function(uint32) internal pure returns (uint32) pointer) internal returns (uint32) {
        return pointer(5);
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

// ---- Expect: diagnostics ----
// error: 3:67-68: function 'first' cannot be used in contract 'D', which is not derived from contract 'A'
// error: 8:21-22: function 'second' cannot be used in contract 'D', which is not derived from contract 'A'
