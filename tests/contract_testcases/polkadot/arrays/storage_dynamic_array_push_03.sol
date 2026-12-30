contract C {
    struct Point {
        uint32 x;
        uint32 y;
    }

    uint32[] list;
    uint32[4] fixed_list;
    Point[] points;

    function valid() public returns (uint32) {
        list.push() = 1;
        points.push().x = 2;
        points.push().y += 3;
        points.push() = Point(4, 5);
        return list.push();
    }

    function wrong_type() public {
        list.push() = true;
    }

    function truncated(uint64 value) public {
        list.push() = value;
    }

    function popped() public {
        list.pop() = 2;
    }

    function operator() public {
        list.push() += 2;
    }

    function fixed_length() public {
        fixed_list.push() = 2;
    }
}

// ---- Expect: diagnostics ----
// error: 20:23-27: conversion from bool to uint32 not possible
// error: 24:23-28: implicit conversion would truncate from uint64 to uint32
// error: 28:14-17: expression is not assignable
// error: 32:14-18: expression is not assignable
// error: 36:20-24: method 'push()' not allowed on fixed length array
