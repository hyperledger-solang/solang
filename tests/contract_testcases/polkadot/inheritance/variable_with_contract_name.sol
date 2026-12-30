contract A {
    uint32 internal a = 1;
    uint32 private p = 2;
    uint32 constant k = 3;
}

contract B is A {
    uint32 b = A.a + A.k;

    function f(uint32 a) public returns (uint32) {
        A.a = a;
        B.b += A.a;
        return B.b;
    }

    function private_variable() public returns (uint32) {
        return A.p;
    }

    // solc also requires the contract which declares the variable
    function wrong_contract() public returns (uint32) {
        return B.a;
    }
}

contract C {
    function not_a_base() public returns (uint32) {
        return A.a;
    }
}

contract D is A {
    uint32 constant c = A.a;
}

// ---- Expect: diagnostics ----
// error: 17:16-19: variable 'p' of contract 'A' is private
// 	note 3:5-25: declaration of 'p'
// error: 22:16-17: contract 'B' does not have a member called 'a'
// error: 28:16-19: need instance of contract 'A' to get variable value 'a'
// error: 33:25-28: cannot read contract variable 'a' in constant expression
