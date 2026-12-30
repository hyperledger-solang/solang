// Functions and events with the same name can be imported from several files
import "./overloads_a.sol";
import "./overloads_b.sol";
import {size as count} from "./overloads_b.sol";
// The same function can be imported more than once
import {size} from "./overloads_a.sol";

function size(string memory value) pure returns (uint32) {
    return uint32(bytes(value).length);
}

event Sent(string to);

contract C {
    function f(uint32 value) public returns (uint32) {
        emit Sent(value);
        emit Sent(value, true);
        emit Sent("abc");

        return size(value) + size(true) + size("abc") + count(value) + count(false);
    }
}

// ---- Expect: diagnostics ----
