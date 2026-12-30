import {Base, twice as double} from "./functions.sol";

// This is not the function in the other file
function twice(uint32 value) pure returns (uint32) {
    return value + value;
}

// This has the signature of a function in `Base`
function add(uint32 left, uint32 right) pure returns (uint32) {
    return left + right;
}

function twice(bool value) pure returns (bool) {
    return value;
}

contract C {
    function f() public pure returns (uint32) {
        return twice(1) + double(2) + add(3, 4);
    }
}

// ---- Expect: diagnostics ----
