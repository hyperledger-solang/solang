import "./functions.sol";
import {twice as double} from "./functions.sol";

// These functions are imported
function twice(uint32 value) pure returns (uint32) {
    return value + value;
}

function double(uint32 value) pure returns (uint32) {
    return value + value;
}

function other(uint32 value) pure returns (uint32) {
    return value;
}

function other(uint32 number) pure returns (uint32) {
    return number;
}

// ---- Expect: diagnostics ----
// error: 5:1-51: overloaded function with this signature already exist
// 	note 1:1-51: location of previous definition
// error: 9:1-52: overloaded function with this signature already exist
// 	note 1:1-51: location of previous definition
// error: 17:1-52: overloaded function with this signature already exist
// 	note 13:1-51: location of previous definition
