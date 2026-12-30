import "./module.sol" as Module;
import "./module_chain.sol" as Chain;

contract C {
    function constants() public pure returns (uint32) {
        return Module.LIMIT + Module.Numbers.BASE + Chain.Inner.LIMIT + Chain.Inner.Numbers.BASE;
    }

    function functions() public pure returns (uint32) {
        function(uint32) internal pure returns (uint32) first = Module.twice;
        function(uint32) internal pure returns (uint32) second = Module.Numbers.next;
        return first(1) + second(2) + Module.add(3) + Module.add(4, 5);
    }
}

// ---- Expect: diagnostics ----
