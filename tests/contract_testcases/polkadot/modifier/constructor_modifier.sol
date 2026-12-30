contract Other {
    modifier om() {
        _;
    }

    function other() public {}
}

contract Base {
    modifier bm(uint32 x) {
        _;
    }

    function plain() public {}
}

contract A is Base {
    // these are fine
    constructor() bm(1) Base() Base.bm(2) {}

    function f1() public Base.bm(3) {}

    function f2() public bm(r) returns (uint32 r) {}
}

contract B is Base {
    constructor() nothing {}

    function f1() public nothing {}

    function f2() public Other.om {}

    function f3() public Base.bm {}

    function f4() public Base.nothing(1) {}
}

contract C is Base {
    constructor() bm {}
}

contract D is Base {
    constructor() Base.bm(true) {}
}

contract E is Base {
    constructor() Other.om {}
}

contract F is Base {
    constructor() plain {}
}

// ---- Expect: diagnostics ----
// warning: 10:24-25: function parameter 'x' is unused
// warning: 23:48-49: return variable 'r' has never been assigned
// error: 27:19-26: 'nothing' not found
// error: 29:26-33: unknown modifier 'nothing'
// error: 31:5-34: unknown modifier 'Other.om' on function
// error: 33:26-33: modifier expects 1 arguments, 0 provided
// error: 35:5-41: unknown modifier 'Base.nothing' on function
// error: 39:19-21: modifier expects 1 arguments, 0 provided
// error: 43:27-31: conversion from bool to uint32 not possible
// error: 47:25-27: 'om' is a function
// error: 51:19-24: 'plain' not found
