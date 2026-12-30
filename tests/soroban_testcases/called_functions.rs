// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

/// Free functions and library functions can be called in the arguments of a modifier
#[test]
fn modifier_arguments() {
    let runtime = build_solidity(
        r#"function twice(uint32 value) pure returns (uint32) {
            return value * 2;
        }

        // only called by next()
        function one() pure returns (uint32) {
            return 1;
        }

        library Numbers {
            modifier below(uint32 value, uint32 limit) {
                require(value < limit);
                _;
            }

            function next(uint32 value) internal pure returns (uint32) {
                return value + one();
            }

            function small(uint32 value) internal pure below(value, twice(50)) returns (uint32) {
                return value;
            }
        }

        contract Counter {
            uint32 count;

            modifier add(uint32 value) {
                count += value;
                _;
            }

            function run(uint32 value) public add(twice(value)) add(Numbers.next(value)) returns (uint32) {
                return count;
            }

            function small(uint32 value) public returns (uint32) {
                return Numbers.small(value);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "run", vec![10_u32.into_val(env)]);
    assert_eq!(u32::from_val(env, &res), 31);

    let res = runtime.invoke_contract(addr, "small", vec![99_u32.into_val(env)]);
    assert_eq!(u32::from_val(env, &res), 99);

    runtime.invoke_contract_expect_error(addr, "small", vec![100_u32.into_val(env)]);
}

/// The same for the last part of a `for` statement
#[test]
fn for_statement() {
    let runtime = build_solidity(
        r#"function twice(uint32 value) pure returns (uint32) {
            return value * 2;
        }

        function three() pure returns (uint32) {
            return 3;
        }

        contract Loops {
            function run() public returns (uint32, uint32) {
                uint32 first = 0;
                uint32 second = 0;

                for (uint32 i = 1; i < 100; i = twice(i)) {
                    first++;
                }

                for (uint32 i = 0; i < 100; i += three()) {
                    second++;
                }

                return (first, second);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, "run", vec![]);

    assert_eq!(<(u32, u32)>::from_val(&runtime.env, &res), (7, 34));
}

/// The same for the arguments of the constructor of a base contract, both on the constructor and in
/// the definition of a contract
#[test]
fn base_constructor_arguments() {
    let runtime = build_solidity(
        r#"function twice(uint32 value) pure returns (uint32) {
            return value * 2;
        }

        function thrice(uint32 value) pure returns (uint32) {
            return value * 3;
        }

        abstract contract First {
            uint32 internal first;

            constructor(uint32 value) {
                first = value;
            }
        }

        abstract contract Second {
            uint32 internal second;

            constructor(uint32 value) {
                second = value;
            }
        }

        abstract contract Middle is First(thrice(5)) {}

        contract Final is Middle, Second {
            constructor() Second(twice(4)) {}

            function values() public returns (uint32, uint32) {
                return (first, second);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, "values", vec![]);

    assert_eq!(<(u32, u32)>::from_val(&runtime.env, &res), (15, 8));
}

/// The name of a function without a call has no effect, also if the function is in another contract
#[test]
fn name_without_call() {
    let runtime = build_solidity(
        r#"contract Counter {
            uint32 count;

            function run() public returns (uint32) {
                Other.first;
                Numbers.second;
                run;
                count += 1;
                return count;
            }
        }

        abstract contract Other {
            function first(uint32 value) public pure returns (uint32) {
                return value + 1;
            }
        }

        library Numbers {
            function second(uint32 value) internal pure returns (uint32) {
                return value + 2;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "run", vec![]);
    assert_eq!(u32::from_val(env, &res), 1);
}
