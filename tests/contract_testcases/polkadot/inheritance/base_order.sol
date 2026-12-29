contract X {
    function x() public pure {}
}

contract A is X {
    function a() public pure {}
}

contract B is X, A {
    function b() public pure {}
}

// A must come after X, since X is a base of A
contract C is A, X {
    function c() public pure {}
}

// This is not reported again
contract D is C {
    function d() public pure {}
}

abstract contract E is A, B {}

abstract contract F is B, A {}

// ---- Expect: diagnostics ----
// error: 14:10-11: the base contracts of 'C' cannot be ordered, they must be listed from most base-like to most derived
// error: 25:19-20: the base contracts of 'F' cannot be ordered, they must be listed from most base-like to most derived
