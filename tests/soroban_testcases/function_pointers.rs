// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, TryFromVal, Val};

// Calls through internal function pointers must use the Soroban calling convention:
// a single return value is returned directly, there is no return code, and several
// return values are written through pointers.

// from sorobench: functionCall/call_internal_function_via_expression.sol
#[test]
fn call_through_local_pointer() {
    let runtime = build_solidity(
        r#"contract C {
    function double(uint64 v) internal pure returns (uint64) {
        return v * 2;
    }

    function triple(uint64 v) internal pure returns (uint64) {
        return v * 3;
    }

    function f(uint64 v, bool d) public pure returns (uint64) {
        function(uint64) internal pure returns (uint64) op = triple;
        if (d) {
            op = double;
        }
        return op(v);
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "f", vec![7_u64.into_val(env), true.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 14);

    let res = runtime.invoke_contract(addr, "f", vec![7_u64.into_val(env), false.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 21);
}

// from sorobench: functionTypes/pass_function_types_internally.sol
#[test]
fn pointer_passed_as_argument() {
    let runtime = build_solidity(
        r#"contract C {
    function inc(uint64 v) internal pure returns (uint64) {
        return v + 1;
    }

    function apply(function(uint64) internal pure returns (uint64) op, uint64 v)
        internal pure returns (uint64)
    {
        return op(op(v));
    }

    function f(uint64 v) public pure returns (uint64) {
        return apply(inc, v);
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "f", vec![40_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 42);
}

// no return value, and several return values
#[test]
fn pointer_with_no_or_multiple_returns() {
    let runtime = build_solidity(
        r#"contract C {
    uint64 counter;

    function bump() internal {
        counter += 1;
    }

    function divmod(uint64 a, uint64 b) internal pure returns (uint64, uint64) {
        return (a / b, a % b);
    }

    function run() public returns (uint64) {
        function() internal op = bump;
        op();
        op();
        return counter;
    }

    function split(uint64 a, uint64 b) public pure returns (uint64, uint64) {
        function(uint64, uint64) internal pure returns (uint64, uint64) op = divmod;
        (uint64 q, uint64 r) = op(a, b);
        return (q, r);
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "run", vec![]);
    assert_eq!(u64::from_val(env, &res), 2);

    let res = runtime.invoke_contract(
        addr,
        "split",
        vec![17_u64.into_val(env), 5_u64.into_val(env)],
    );
    let res = soroban_sdk::Vec::<Val>::try_from_val(env, &res).unwrap();
    assert_eq!(u64::from_val(env, &res.get(0).unwrap()), 3);
    assert_eq!(u64::from_val(env, &res.get(1).unwrap()), 2);
}

// from sorobench: libraries/internal_library_function_pointer.sol
#[test]
fn library_function_pointer() {
    let runtime = build_solidity(
        r#"library L {
    function sq(uint64 v) internal pure returns (uint64) {
        return v * v;
    }
}

contract C {
    function f(uint64 v) public pure returns (uint64) {
        function(uint64) internal pure returns (uint64) op = L.sq;
        return op(v);
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "f", vec![9_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 81);
}

// from sorobench: virtualFunctions/internal_virtual_function_calls_through_dispatch.sol
#[test]
fn virtual_function_pointer() {
    let runtime = build_solidity(
        r#"abstract contract Base {
    function value() internal pure virtual returns (uint64) {
        return 1;
    }

    function f() public pure returns (uint64) {
        function() internal pure returns (uint64) op = value;
        return op();
    }
}

contract C is Base {
    function value() internal pure override returns (uint64) {
        return 2;
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "f", vec![]);
    assert_eq!(u64::from_val(env, &res), 2);
}
