contract C {
    bytes data;

    function integer() public view returns (uint64) {
        uint64 x = data[0];

        return x;
    }

    function account() public view returns (address) {
        address a = data[0];

        return a;
    }

    function boolean() public view returns (bool) {
        return data[0];
    }

    function fine() public view returns (bytes4) {
        return data[0];
    }
}

// ---- Expect: diagnostics ----
// error: 5:20-27: implicit conversion to uint64 from bytes1 not allowed
// error: 11:21-28: implicit conversion to address from bytes1 not allowed
// error: 17:16-23: conversion from bytes1 to bool not possible
