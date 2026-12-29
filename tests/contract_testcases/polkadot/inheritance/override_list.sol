interface I {
    function f() external;
}

abstract contract A is I {
    function f() public virtual override(I) {}

    function g() internal virtual {}
}

// This function overrides A.f, not I.f
abstract contract B is A {
    function f() public virtual override(A) {}
}

// It was required to list all of them, so this is still allowed
abstract contract C is A {
    function f() public virtual override(I, A) {}
}

contract D is B, C {
    function f() public override(B, C) {}
}

contract Missing is B, C {
    function f() public override(B) {}
}

abstract contract G {
    function g() internal virtual {}
}

abstract contract H is A {
    function g() internal virtual override {}
}

// H overrides A.g, and G is not related to A
contract Unrelated is G, H {
    function g() internal override(G, H) {}
}

contract Missing2 is G, H {
    function g() internal override(H) {}
}

contract Extra is G, H {
    function g() internal override(G, H, A) {}
}

contract Ambiguous is G, H {}

contract Super is H {
    function s() public {
        function() internal h = super.h;
        function() internal ok = super.g;
        h();
        ok();
    }
}

// ---- Expect: diagnostics ----
// error: 26:25-36: function 'f' override list does not contain 'C'
// 	note 18:5-47: previous definition of function 'f'
// error: 30:5-34: function 'g' with this signature already defined
// 	note 34:5-43: previous definition of function 'g'
// error: 43:27-38: function 'g' missing overrides 'G', specify 'override(G,H)'
// error: 47:27-44: function 'g' includes extraneous overrides 'A', specify 'override(G,H)'
// error: 54:39-40: base contracts of 'Super' do not have a function called 'h'
