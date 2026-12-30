// RUN: --target polkadot --emit cfg
contract test {
/******************/
/* Multiply tests */
/******************/

// BEGIN-CHECK: test::function::f1
    function f1()  pure public {
        for (uint i = 0; i < 10; i++) {
            // this multiply can be done with a 64 bit instruction
            print("i:{}".format(i * 100));
        }
// CHECK: zext uint256 ((trunc uint64 %i) * uint64 100)
    }

// BEGIN-CHECK: test::function::f2
    function f2(bool x) pure public {
        uint i = 0;

        for (;;) {
            print("i:{}".format(i * 100));
            i += 1;
            if (x)
                break;
        }
// CHECK: %i * uint256 100
    }


// BEGIN-CHECK: test::function::f3
    function f3(bool x) pure public {
        uint i = 0;

        for (;;) {
            print("i:{}".format((i & 255) * 100));
            i += 1;
            if (x)
                break;
        }
// CHECK: (zext uint256 ((trunc uint64 (%i & uint256 255)) * uint64 100))
    }

// BEGIN-CHECK: test::function::f4
    function f4() pure public {
        for (uint i = 0; i < 10; i++) {
            unchecked {
                // this multiply can be done with a 64 bit instruction
                print("i:{}".format(i * 32768));
            }
        }
// CHECK: (%i << uint256 15)
        for (uint i = 0; i < 10; i++) {
            // Do not disable overflow checks
            print("i:{}".format(i * 32768));
        }
// NOT CHECK: (%i << uint256 15)
    }

// BEGIN-CHECK: test::function::f5
    function f5() pure public {
        for (int i = -50; i < -10; i++) {
            // this multiply can be done with a 64 bit instruction
            print("i:{}".format(i * 32769));
        }
// CHECK: sext int256 ((trunc int64 %i) * int64 32769)
    }

/******************/
/* Division tests */
/******************/

// BEGIN-CHECK: test::function::f6
    function f6() pure public {
        for (uint i = 1E9; i < 1E9+10; i++) {
            print("i:{}".format(i / 32768));
        }
// CHECK: (%i >> uint256 15)
    }

// BEGIN-CHECK: test::function::f7
    function f7(uint64 arg1) pure public {
        // we're upcasting to 256 bits, but known bits will track this
        uint i = arg1;
        print("i:{}".format(i / 1e6));
// CHECK: (zext uint256 (unsigned divide (trunc uint64 %i) / uint64 1000000)
    }

// BEGIN-CHECK: test::function::f8
    function f8() pure public {
        // too many values to track; (101 values)
        for (uint i = 1e9; i < 1e9+101; i++) {
            print("i:{}".format(i / 1e6));
        }
// CHECK: (unsigned divide %i / uint256 1000000)
    }


/****************/
/* Modulo tests */
/****************/

// BEGIN-CHECK: test::function::f9
    function f9() pure public {
        // too many values to track; (101 values)
        for (uint i = 1e9; i < 1e9+101; i++) {
            print("i:{}".format(i % 0x1_0000_0000));
        }
// CHECK: (%i & uint256 4294967295)
    }

// BEGIN-CHECK: test::function::f10
    function f10() pure public {
        for (int i = 30; i >= 0; i--) {
            print("i:{}".format(i % 0x1_0000_0001));
        }
// CHECK: sext int256 (signed modulo (trunc int64 %i) % int64 4294967297)
    }

// BEGIN-CHECK: test::function::f11
    function f11() pure public {
        for (int i = 0; i != 102; i++) {
            print("i:{}".format(i % 0x1_0000_0001));
        }
                // CHECK: (signed modulo %i % int256 4294967297)
    }

/*********************************/
/* Tests for the possible values */
/*********************************/
    uint256 stored;
    uint64[] list;

// BEGIN-CHECK: test::function::f12
    function f12(bool x, bool y) pure public returns (uint256) {
        uint256 a = 2 ** 40;
        uint256 b = 2 ** 40;
        if (x) {
            a = 1;
        }
        if (y) {
            b = 1;
        }
        // 2**40 * 2**40 is possible too
        uint256 c = a * b;
        if (x) {
            c += 1;
        }
        return c * 3;
// CHECK: return (%c * uint256 3)
    }

// BEGIN-CHECK: test::function::f13
    function f13(uint256 x) view public returns (uint256) {
        // nothing is known about a value from storage
        return stored * x;
// CHECK: * (arg #0))
    }

// BEGIN-CHECK: test::function::f14
    function f14() view public returns (uint256) {
        uint256 a = 1;
        if (stored < 5) {
            a = stored;
        }
        return a * 3;
// CHECK: return (%a * uint256 3)
    }

// BEGIN-CHECK: test::function::f15
    function f15() public returns (uint256) {
        // this can be any 64 bit value
        uint256 a = list.pop();
        return a * 10;
// CHECK: return (%a * uint256 10)
    }

// BEGIN-CHECK: test::function::f16
    function f16() pure public returns (uint256) {
        uint256 a = 1;
        for (uint32 i = 0; i < 3; i++) {
            a = a * 10;
            // more values than we keep track of
            for (uint32 j = 0; j < 150; j++) {
                a += 1e18;
            }
        }
        return a * 2;
// CHECK: return (%a * uint256 2)
    }

// BEGIN-CHECK: test::function::f17
    function f17(uint n) pure public {
        for (uint i = 0; i < 10; i++) {
            if (n < i) {
                break;
            }
            // both loops have clear bounds
            for (int8 j = 5; j != -5; j--) {
                print("i:{}".format(i * 100));
            }
        }
// CHECK: zext uint256 ((trunc uint64 %i) * uint64 100)
    }

// BEGIN-CHECK: test::function::f18
    function f18(uint x) pure public returns (uint256 a) {
        a = 1;
        assembly {
            switch x
            case 0 { a := shl(100, a) }
            default { a := 7 }

            if lt(x, 5) { x := 1 }
        }
        return a * 3;
// CHECK: return (%a * uint256 3)
    }
}
