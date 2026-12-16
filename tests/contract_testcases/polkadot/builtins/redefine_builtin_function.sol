import "polkadot";

contract Foo {
    function chain_extension() public pure {}
}

// ---- Expect: diagnostics ----
// warning: 4:14-29: chain_extension is already defined as a builtin function
