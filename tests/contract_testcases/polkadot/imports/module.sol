uint32 constant LIMIT = 7;

function twice(uint32 value) pure returns (uint32) {
    return value * 2;
}

function add(uint32 value) pure returns (uint32) {
    return value + 1;
}

function add(uint32 left, uint32 right) pure returns (uint32) {
    return left + right;
}

library Numbers {
    uint32 constant BASE = 5;

    function next(uint32 value) internal pure returns (uint32) {
        return value + 1;
    }
}

// ---- Expect: diagnostics ----
// warning: 1:1-26: global constant 'LIMIT' has never been used
// warning: 16:5-29: storage variable 'BASE' has been assigned, but never read
