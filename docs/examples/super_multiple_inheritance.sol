abstract contract a {
    function func() internal virtual returns (string) {
        return "a";
    }
}

abstract contract b is a {
    function func() internal virtual override returns (string) {
        return string.concat("b", super.func());
    }
}

abstract contract c is a {
    function func() internal virtual override returns (string) {
        return string.concat("c", super.func());
    }
}

contract d is b, c {
    function func() internal override(b, c) returns (string) {
        return string.concat("d", super.func());
    }

    function bar() public returns (string) {
        // this will return "dcba"
        return func();
    }
}
