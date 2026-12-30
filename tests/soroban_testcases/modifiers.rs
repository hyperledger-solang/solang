// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, SorobanEnv};
use soroban_sdk::{FromVal, IntoVal};

const SRC: &str = r#"contract C {
    uint64 count;

    modifier positive(uint64 x) {
        require(x > 0, "x must be positive");
        _;
    }

    function add(uint64 x) public positive(x) returns (uint64) {
        count += x;
        return count;
    }
}"#;

#[test]
fn modifier_runs_before_body() {
    let runtime = build_solidity(SRC, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    // the check passes, so the body runs, and storage is kept between calls
    let res = runtime.invoke_contract(addr, "add", vec![5_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 5);
    let res = runtime.invoke_contract(addr, "add", vec![3_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 8);

    // the check fails, so the call reverts before the body runs
    let logs = runtime.invoke_contract_expect_error(addr, "add", vec![0_u64.into_val(env)]);
    assert!(
        logs.iter()
            .any(|log| log.contains("require condition failed")),
        "{logs:?}"
    );
}

#[test]
fn stacked_modifiers_all_run() {
    let runtime = build_solidity(
        r#"contract C {
        modifier positive(uint64 x) {
            require(x > 0);
            _;
        }

        modifier small(uint64 x) {
            require(x < 100);
            _;
        }

        function double(uint64 x) public pure positive(x) small(x) returns (uint64) {
            return x * 2;
        }
    }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "double", vec![5_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 10);

    // each modifier can stop the call
    for bad in [0_u64, 100] {
        let logs = runtime.invoke_contract_expect_error(addr, "double", vec![bad.into_val(env)]);
        assert!(
            logs.iter()
                .any(|log| log.contains("require condition failed")),
            "{logs:?}"
        );
    }
}

#[test]
fn unused_modifier_compiles() {
    let runtime = build_solidity(
        r#"contract C {
        modifier positive(uint64 x) {
            require(x > 0);
            _;
        }

        function get() public pure returns (uint64) {
            return 7;
        }
    }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "get", vec![]);
    assert_eq!(u64::from_val(&runtime.env, &res), 7);
}

/// Function numbers count every function in the file, cfg numbers count only this contract's
/// cfgs. The interface's functions come first, so `add` has a function number that is not its
/// cfg number; the public entry must call `add` by its cfg number.
#[test]
fn call_by_cfg_number_not_function_number() {
    let runtime = build_solidity(
        r#"interface I {
        function one() external returns (uint64);
        function two(uint64 x) external returns (uint64);
    }

    contract C {
        function add(uint64 x, uint64 y) public pure returns (uint64) {
            return x + y;
        }
    }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let args = vec![2_u64.into_val(env), 3_u64.into_val(env)];
    let res = runtime.invoke_contract(addr, "add", args);
    assert_eq!(u64::from_val(env, &res), 5);
}

/// The modifiers of a constructor run after the constructors of the bases, and before its own body.
/// The expected values in this and the next tests are what the EVM returns.
#[test]
fn constructor_with_modifiers() {
    let mut runtime = SorobanEnv::new();

    let addr = runtime.deploy_contract_with_args(
        r#"
        abstract contract Base {
            uint64 public log;

            modifier around(uint64 x) {
                log = log * 10 + x;
                _;
                log = log * 10 + x + 1;
            }

            constructor(uint64 a) around(a) {
                log = log * 10 + 9;
            }
        }

        contract C is Base {
            uint64 public limit;

            constructor(uint64 a, uint64 b) around(b) Base(a) around(3) {
                if (b > 6) {
                    limit = a + b;
                    return;
                }
                limit = 1000;
            }
        }
        "#,
        (5u64, 7u64),
    );

    // Base: 5, 9, 6 and C: 7, 3, 4, 8
    let res = runtime.invoke_contract(&addr, "log", vec![]);
    assert_eq!(u64::from_val(&runtime.env, &res), 5_967_348);

    let res = runtime.invoke_contract(&addr, "limit", vec![]);
    assert_eq!(u64::from_val(&runtime.env, &res), 12);
}

#[test]
fn initializer_modifier_on_constructor() {
    // This is how the upgradeable contracts of OpenZeppelin use it
    let runtime = build_solidity(
        r#"
        abstract contract Initializable {
            bool started;
            bool running;

            modifier initializer() {
                bool top = !running;
                require(top && !started, "already initialized");
                started = true;
                running = true;
                _;
                running = false;
            }

            modifier onlyInitializing() {
                require(running, "not initializing");
                _;
            }
        }

        contract Token is Initializable {
            uint64 supply;

            constructor() initializer {
                set_supply(1000);
            }

            function set_supply(uint64 v) internal onlyInitializing {
                supply = v;
            }

            function init_again() public initializer {
                set_supply(1);
            }

            function change() public {
                set_supply(2);
            }

            function total() public view returns (uint64) {
                return supply;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();

    runtime.invoke_contract_expect_error(addr, "init_again", vec![]);
    runtime.invoke_contract_expect_error(addr, "change", vec![]);

    let res = runtime.invoke_contract(addr, "total", vec![]);
    assert_eq!(u64::from_val(&runtime.env, &res), 1000);
}

#[test]
fn modifier_of_base_contract() {
    // `m` is the most derived one, `A.m` and `B.m` are always the ones of these contracts
    let runtime = build_solidity(
        r#"
        abstract contract A {
            uint64 v;
            modifier m virtual { v = v * 10 + 1; _; }

            constructor() m {
                v = v * 10 + 4;
            }
        }

        abstract contract B is A {
            modifier m virtual override { v = v * 10 + 2; _; }
        }

        contract C is B {
            modifier m override { v = v * 10 + 3; _; }

            constructor() A.m B.m m C.m {
                v = v * 10 + 5;
            }

            function f() public A.m m B.m returns (uint64) {
                return v;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "f", vec![]);
    assert_eq!(u64::from_val(&runtime.env, &res), 3_412_335_132);
}

#[test]
fn return_value_in_modifier_argument() {
    // The return values are 0 at the time when the arguments of the modifier are evaluated
    let runtime = build_solidity(
        r#"
        contract C {
            uint64 v;

            modifier after_call(uint64 a) {
                _;
                v = v * 10 + a + 1;
            }

            modifier skip(string memory a, uint64 b) {
                if (bytes(a).length + b > 2) _;
            }

            function f(uint64 a) public after_call(r) after_call(a) returns (uint64 r) {
                r = a;
            }

            function g(uint64 a) public skip(s, a) returns (uint64 r, string memory s) {
                r = 7;
                s = "abc";
            }

            function get() public view returns (uint64) {
                return v;
            }

            function lengths() public returns (uint64) {
                (uint64 a, string memory b) = g(2);
                (uint64 c, string memory d) = g(3);
                return a * 1000 + uint64(bytes(b).length) * 100 + c * 10 + uint64(bytes(d).length);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "f", vec![5_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 5);

    let res = runtime.invoke_contract(addr, "get", vec![]);
    assert_eq!(u64::from_val(env, &res), 61);

    let res = runtime.invoke_contract(addr, "lengths", vec![]);
    assert_eq!(u64::from_val(env, &res), 73);
}

/// The arguments of a modifier can assign the return values of the function. The function starts with
/// those values. They are not returned by a modifier which does not run the function.
#[test]
fn return_value_changed_in_modifier_argument() {
    let runtime = build_solidity(
        r#"
        contract C {
            struct S {
                uint64 a;
                uint64 b;
            }

            uint64 log;
            uint64[] list;

            modifier once(uint64 a) {
                log = log * 100 + a;
                _;
                log = log * 100 + a;
            }

            modifier twice(uint64 a) {
                log = log * 100 + a;
                _;
                _;
            }

            modifier only_if(uint64 a) {
                if (a > 5) _;
            }

            modifier set_first(S memory s, uint64 a) {
                s.a = a;
                _;
                log = log * 100 + s.a;
            }

            modifier append(uint64[] storage s) {
                s.push(5);
                _;
            }

            function nested() internal once(r = 5) once(r += 2) returns (uint64 r) {
                r += 1;
            }

            function repeated() internal twice(r = 5) returns (uint64 r) {
                r += 1;
            }

            function maybe(uint64 v) internal only_if(r = v) returns (uint64 r) {
                r += 1;
            }

            function in_memory() internal set_first(s, 4) returns (S memory s, uint64) {
                s.a += 1;
                s.b = 2;
                return (s, 8);
            }

            function in_storage() internal append(s = list) returns (uint64[] storage s) {
                s.push(6);
            }

            function test_nested() public returns (uint64, uint64) {
                return (nested(), log);
            }

            function test_repeated() public returns (uint64, uint64) {
                return (repeated(), log);
            }

            function test_maybe() public returns (uint64, uint64) {
                return (maybe(5), maybe(6));
            }

            function test_in_memory() public returns (uint64, uint64) {
                (S memory s, uint64 c) = in_memory();
                return (s.a * 100 + s.b * 10 + c, log);
            }

            function test_in_storage() public returns (uint64, uint64) {
                uint64[] storage s = in_storage();
                return (uint64(s.length), list[0] * 10 + list[1]);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    // the same values as solc with the IR code generator. Each function starts with the log of the
    // one before
    for (name, expected) in [
        ("test_nested", (8, 5_07_07_05)),
        ("test_repeated", (6, 5_07_07_05_05)),
        ("test_maybe", (0, 7)),
        ("test_in_memory", (528, 5_07_07_05_05_05)),
        ("test_in_storage", (2, 56)),
    ] {
        let res = runtime.invoke_contract(addr, name, vec![]);
        assert_eq!(<(u64, u64)>::from_val(env, &res), expected, "{name}");
    }
}
