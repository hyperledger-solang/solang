import "./module.sol" as Module;

contract C {
    function not_found() public pure returns (uint32) {
        return Module.OTHER;
    }

    function not_found_in_library() public pure returns (uint32) {
        return Module.Numbers.OTHER;
    }

    function overloaded() public pure {
        function(uint32) internal pure returns (uint32) value = Module.add;
        value(1);
    }

    function assign() public {
        Module.LIMIT = 3;
    }

    function module() public {
        Module;
    }
}

// ---- Expect: diagnostics ----
// error: 5:23-28: 'OTHER' not found
// error: 9:23-30: contract 'Numbers' does not have a member called 'OTHER'
// error: 13:72-75: function 'add' is overloaded
// error: 18:16-21: cannot assign to constant 'LIMIT'
// error: 22:9-15: 'Module' is an import
