contract slice {
    struct S {
        uint64 a;
        uint64[] b;
    }

    bytes stored;

    function foo(
        bytes calldata x,
        uint64[] calldata y,
        S calldata z
    ) public returns (bytes) {
        bytes x1 = x[1:];
        bytes x2 = x[1:2];
        bytes x3 = x[:2];
        bytes calldata x4 = x[:];

        y[x[1]:y[2]][0];
        z.b[1:].length;
        (true ? x : x4)[1:][:2];

        return bar(x)[2:];
    }

    function bar(bytes calldata x) internal returns (bytes calldata) {
        return x;
    }

    function memory_bytes(bytes memory x) public {
        x[1:];
    }

    function no_location(bytes x) public {
        x[1:];
    }

    function storage_bytes() public {
        stored[:2];
    }

    function fixed_length(uint64[4] calldata x) public {
        x[1:2];
    }

    function dynamic_element(string[] calldata x) public {
        x[1:2];
    }

    function nested_array(uint64[][] calldata x) public {
        x[1:];
    }

    function dynamic_struct(S[] calldata x) public {
        x[:2];
    }

    function not_an_array(int8 x) public {
        x[1:2];
    }

    function signed_start(bytes calldata x, int8 i) public {
        x[i:];
    }

    function bool_end(bytes calldata x) public {
        x[:true];
    }

    function negative(bytes calldata x) public {
        x[1 - 2:];
    }

    function assign(bytes calldata x) public {
        x[1:2] = x;
    }

    function storage_variable(bytes calldata x) public {
        bytes storage y = x[1:];
    }
}

// ---- Expect: diagnostics ----
// warning: 14:15-17: local variable 'x1' is unused
// warning: 15:15-17: local variable 'x2' is unused
// warning: 16:15-17: local variable 'x3' is unused
// error: 31:9-14: slice is only supported for dynamic calldata arrays
// error: 35:9-14: slice is only supported for dynamic calldata arrays
// error: 39:9-19: slice is only supported for dynamic calldata arrays
// error: 43:9-15: slice is only supported for dynamic calldata arrays
// error: 47:9-15: slice is not supported for arrays with elements of dynamic type 'string'
// error: 51:9-14: slice is not supported for arrays with elements of dynamic type 'uint64[]'
// error: 55:9-14: slice is not supported for arrays with elements of dynamic type 'struct slice.S'
// error: 59:9-10: expression is not an array
// error: 63:11-12: implicit conversion would change sign from int8 to uint256
// error: 67:12-16: conversion from bool to uint256 not possible
// error: 71:11-16: negative value -1 does not fit into type uint256. Cannot implicitly convert signed literal to unsigned type.
// error: 75:9-15: expression is not assignable
// error: 79:27-32: conversion from bytes to bytes storage not possible
