contract c {
    uint64[] numbers;
    uint64[2] two;
    int64[] signed;
    uint64[][] nested;

    // these are fine
    function widen(uint32[] calldata a, uint64[1] memory b, uint32[3][] memory d) public {
        numbers = a;
        numbers = b;
        two = b;
        nested = d;
        nested.push(a);
    }

    function narrow(uint128[] memory a) public {
        numbers = a;
    }

    function change_sign(uint32[] memory a) public {
        signed = a;
    }

    function too_long(uint64[3] memory a) public {
        two = a;
    }

    function unknown_length(uint64[] memory a) public {
        two = a;
    }

    function inner_narrow(uint128[][] memory a) public {
        nested = a;
    }

    function push_narrow(uint128[] memory a) public {
        nested.push(a);
    }

    // arrays in memory are not copied, so the type must be the same
    function memory_array(uint32[] memory a) public pure returns (uint64[] memory b) {
        b = a;
    }
}

// ---- Expect: diagnostics ----
// error: 17:19-20: conversion from uint128[] to uint64[] not possible
// error: 21:18-19: conversion from uint32[] to int64[] not possible
// error: 25:15-16: conversion from uint64[3] to uint64[2] not possible
// error: 29:15-16: conversion from uint64[] to uint64[2] not possible
// error: 33:18-19: conversion from uint128[][] to uint64[][] not possible
// error: 37:21-22: conversion from uint128[] to uint64[] not possible
// error: 42:13-14: conversion from uint32[] to uint64[] not possible
