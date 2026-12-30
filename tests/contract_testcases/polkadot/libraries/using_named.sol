function add(uint64, uint64 amount) pure returns (uint64) {
    return amount;
}

using {add} for uint64;

contract C {
    function test(uint64 x) public pure returns (uint64) {
        return x.add({amount: 3});
    }

    function wrong(uint64 x) public pure returns (uint64) {
        return x.add({other: 3});
    }
}

contract Target {
    function pick(uint32 n) external pure returns (uint64) { return n; }
    function pick(uint64 n) external pure returns (uint64) { return n + 1; }
}

library Ext {
    function pick(Target, uint64 n) internal pure returns (uint64) { return n + 2; }
}

contract Caller {
    using Ext for Target;

    function test(Target t) public returns (uint64) {
        return t.pick({n: 1});
    }
}

library Text {
    function copy(uint64, bool, uint64) internal pure returns (string memory) {
        return "other";
    }

    function copy(uint64, string memory value) internal pure returns (string memory) {
        return value;
    }
}

contract Invalid {
    using Text for uint64;

    function test(uint64 x) public pure returns (string memory) {
        return x.copy({value: "a\z"});
    }
}

// ---- Expect: diagnostics ----
// error: 13:16-33: missing argument 'amount' to function 'add'
// error: 30:16-30: function call can be resolved to multiple functions
// 	note 18:5-73: candidate function
// 	note 19:5-77: candidate function
// error: 48:33-34: unknown escape character 'z'
