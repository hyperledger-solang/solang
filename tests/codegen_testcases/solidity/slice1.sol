// RUN: --target polkadot --emit cfg
contract c {
// BEGIN-CHECK: c::function::test1
	function test1() public pure{
		bytes x = "foo1";
		// x is not being used, so it can be a slice bytes1
// CHECK: alloc slice bytes1 uint32 4 "foo1"
	bytes y = x;
	}

// BEGIN-CHECK: c::function::test2
	function test2() public pure returns (bytes) {
		bytes x = "foo2";

		x[1] = 0;
		return x;
		// x is being modified, so it must be a vector
// CHECK: alloc bytes uint32 4 "foo2"
	}

	function foo(bytes x) pure internal {

	}

// BEGIN-CHECK: c::function::test3
	function test3() public pure {
		bytes x = "foo3";

		foo(x);
		// no slices for function arguments yet, so it must be a vector
// CHECK: alloc bytes uint32 4 "foo3"
	}


// BEGIN-CHECK: c::function::test4
	function test4() public pure {
		string x = "foo4";

		// a bunch of stuff that does not need a vector
		if (x == "bar") {
			bool y = true;
		}

		string y = string.concat(x, "if");

		print(x);
// CHECK: alloc slice bytes1 uint32 4 "foo4"
	}

// BEGIN-CHECK: c::function::test5
	function test5() public pure returns (bytes) {
		bytes x = "foo5";

		x.push(0);
		return x;
		// push modifies vectotr
// CHECK: alloc bytes uint32 4 "foo5"
	}

// BEGIN-CHECK: c::function::test6
	function test6() public pure returns (bytes) {
		bytes x = "foo6";

		x.pop();
		return x;
		// pop modifies vectotr
// CHECK: alloc bytes uint32 4 "foo6"
	}


// BEGIN-CHECK: c::function::test7
	function test7() public pure returns (bytes) {
		bytes x = "foo7";

		bytes y = x;
		y[1] = 0;
		return y;
		// x modified via y
// CHECK: alloc bytes uint32 4 "foo7"
	}

// BEGIN-CHECK: c::function::test8
	function test8() public pure returns (bytes) {
		string x = "foo8";

		bytes y = bytes(x);
		y[1] = 0;

		return y;
		// x modified via y
// CHECK: alloc string uint32 4 "foo8"
	}

// BEGIN-CHECK: c::function::test9
	function test9(bool c) public pure {
		string x = "foo9";

		if (c) {
			x = "bar9";
		}

		print(x);
		// both values can reach print(), so they must have the same type as the variable
// CHECK: alloc string uint32 4 "foo9"
// CHECK: alloc string uint32 4 "bar9"
	}

// BEGIN-CHECK: c::function::test10
	function test10(bool c) public pure {
		string x = "foo10";

		if (c) {
			print("bar10");
		}

		print(x);
		// x has the same value on both paths
// CHECK: alloc slice bytes1 uint32 5 "foo10"
	}
}
