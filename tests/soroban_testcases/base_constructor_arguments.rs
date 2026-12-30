// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::FromVal;

/// `Token` has the arguments of its base in the contract definition, and has its own constructor with
/// arguments
#[test]
fn arguments_in_definition_and_constructor() {
    let runtime = build_solidity(
        r#"abstract contract Named {
            uint32 internal name;

            constructor(uint32 value) {
                name = value;
            }
        }

        abstract contract Token is Named(3) {
            uint32 internal supply;

            constructor(uint32 value) {
                supply = value * 10 + name;
            }
        }

        contract Coin is Token {
            constructor() Token(5) {}

            function values() public returns (uint32, uint32) {
                return (name, supply);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, "values", vec![]);

    assert_eq!(<(u32, u32)>::from_val(&runtime.env, &res), (3, 53));
}

/// A contract can be reached on more than one path, and the arguments can be on one of them only
#[test]
fn diamond() {
    let runtime = build_solidity(
        r#"abstract contract Top {
            uint32 internal log;
            uint32 internal top;

            constructor(uint32 value) {
                top = value;
                log = log * 10 + 1;
            }
        }

        abstract contract Left is Top(4) {
            constructor() {
                log = log * 10 + 2;
            }
        }

        abstract contract Right is Left {
            uint32 internal right;

            constructor(uint32 value) {
                right = value;
                log = log * 10 + 3;
            }
        }

        abstract contract Direct is Top {
            constructor(uint32 value) Top(value + 1) {
                log = log * 10 + 4;
            }
        }

        contract First is Left, Right {
            constructor() Right(6) {}

            function values() public returns (uint32, uint32, uint32) {
                return (top, right, log);
            }
        }

        contract Second is Top, Direct {
            constructor() Direct(7) {}

            function values() public returns (uint32, uint32, uint32) {
                return (top, 0, log);
            }
        }"#,
        |_| {},
    );

    let env = &runtime.env;

    for (addr, expected) in runtime.contracts.iter().zip([(4, 6, 123), (8, 0, 14)]) {
        let res = runtime.invoke_contract(addr, "values", vec![]);
        assert_eq!(<(u32, u32, u32)>::from_val(env, &res), expected);
    }
}

/// The arguments in the contract definition can call the functions of the base contract
#[test]
fn function_calls() {
    let runtime = build_solidity(
        r#"abstract contract Base {
            uint32 internal value;

            constructor(uint32 first, uint32 second) {
                value = first * 100 + second;
            }

            function overridden() internal virtual returns (uint32) {
                return 1;
            }

            function number() internal returns (uint32) {
                return overridden() + 10;
            }
        }

        abstract contract Middle is Base(Base.number(), Base.overridden()) {}

        contract Final is Middle {
            constructor() {}

            function overridden() internal override returns (uint32) {
                return 2;
            }

            function result() public returns (uint32) {
                return value;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, "result", vec![]);

    // number() calls the function of the final contract, but `Base.overridden()` is not virtual
    assert_eq!(u32::from_val(&runtime.env, &res), 1201);
}
