contract A {
    int64 public a;

    constructor(int64 value) {
        a = value;
    }
}

contract B is A(1) {
    int64 public b;

    constructor(int64 value) {
        b = value;
    }
}

// A has its arguments from B
contract C is B {
    constructor() B(2) {}
}

// B is found twice
contract D is B(1) {}

contract E is D {}

contract F is D, E {}

contract G is A {
    constructor(int64 value) A(value) {}
}

// A has its arguments from the constructor of G
contract H is A, G {
    constructor() G(2) {}
}

// two different arguments
contract I is A(3), B(4) {}

contract J is B {
    constructor() B(5) A(6) {}
}

// no arguments
contract K is A {
    constructor() {}
}

contract L is B {
    constructor() {}
}

// ---- Expect: diagnostics ----
// error: 9:15-19: duplicate argument for base contract 'A'
// 	note 39:15-19: previous argument for base contract 'A'
// error: 9:15-19: duplicate argument for base contract 'A'
// 	note 42:24-28: previous argument for base contract 'A'
// error: 46:1-48:2: missing arguments to base contract 'A' constructor
// error: 50:1-52:2: missing arguments to base contract 'B' constructor
