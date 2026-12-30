import {size} from "./overloads_a.sol";
// size(uint32) and count(uint32) have the same parameters
import {count as size} from "./overloads_b.sol";
// size is a function
import {Sent as size} from "./overloads_b.sol";

contract C {
    function f(uint32 value) public returns (uint32) {
        return size(value);
    }
}

// ---- Expect: diagnostics ----
// error: 3:18-22: overloaded function with this signature already exist
// 	note 1:10-14: location of previous definition
// error: 5:17-21: size is already defined as a function
// 	note 1:10-14: location of previous definition
