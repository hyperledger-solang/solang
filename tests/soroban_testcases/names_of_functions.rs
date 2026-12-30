// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, SorobanEnv};
use solang::codegen::Options;
use solang::file_resolver::FileResolver;
use solang::{compile, Target};
use soroban_sdk::FromVal;
use std::ffi::OsStr;

/// Build `test.sol`, which imports `module.sol`
fn build_with_module(module: &str, src: &str) -> SorobanEnv {
    let mut cache = FileResolver::default();
    cache.set_file_contents("module.sol", module.to_string());
    cache.set_file_contents("test.sol", src.to_string());

    let (wasm, ns) = compile(
        OsStr::new("test.sol"),
        &mut cache,
        Target::Soroban,
        &Options::default(),
        vec!["unknown".to_string()],
        "0.0.1",
    );

    assert!(!ns.diagnostics.any_errors(), "{:?}", ns.diagnostics);

    let contract = ns
        .contracts
        .iter()
        .filter(|contract| contract.instantiable)
        .position(|contract| contract.id.name == "Test")
        .unwrap();

    SorobanEnv::new_with_contract(wasm[contract].0.clone(), |_| {})
}

/// Two files can have a contract with the same name
#[test]
fn base_contracts() {
    let runtime = build_with_module(
        r#"abstract contract Base {
            uint32 internal calls;

            modifier counted(uint32 step) virtual {
                calls += step;
                _;
            }

            function value() internal virtual counted(1) returns (uint32) {
                return 1;
            }
        }"#,
        r#"import {Base as Other} from "module.sol";

        abstract contract Base is Other {
            function value() internal virtual override counted(20) returns (uint32) {
                return super.value() + 10;
            }
        }

        contract Test is Base {
            function value() internal override returns (uint32) {
                return super.value() + 100;
            }

            function total() public returns (uint32) {
                return value() * 1000 + calls;
            }
        }"#,
    );

    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "total", vec![]);
    assert_eq!(u32::from_val(&runtime.env, &res), 111021);
}

/// Two files can have a library with the same name
#[test]
fn libraries() {
    let runtime = build_with_module(
        r#"library Fee {
            function rate() internal pure returns (uint32) {
                return 3;
            }

            function add(uint32 amount) internal pure returns (uint32) {
                return amount + rate();
            }
        }"#,
        r#"import {Fee as OldFee} from "module.sol";

        library Fee {
            function rate() internal pure returns (uint32) {
                return 5;
            }

            function add(uint32 amount) internal pure returns (uint32) {
                return amount + rate();
            }
        }

        contract Test {
            using Fee for uint32;

            function total() public returns (uint32) {
                uint32 amount = 100;

                return OldFee.add(amount) * 1000 + amount.add();
            }
        }"#,
    );

    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "total", vec![]);
    assert_eq!(u32::from_val(&runtime.env, &res), 103105);
}

/// `value(uint32)` and `value__uint32()` had the same name in the binary
#[test]
fn name_with_type() {
    let runtime = build_solidity(
        r#"contract Test {
            function value(uint32 x) internal pure returns (uint32) {
                return x + 1;
            }

            function value__uint32() internal pure returns (uint32) {
                return 7;
            }

            function total() public returns (uint32) {
                return value(1) * 100 + value__uint32();
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "total", vec![]);
    assert_eq!(u32::from_val(&runtime.env, &res), 207);
}

/// The parameters of overloads can differ only in user-defined types
#[test]
fn user_defined_types() {
    let runtime = build_solidity(
        r#"type Price is uint32;

        library Lib {
            function set(mapping(uint32 => Price) storage list, Price value) internal {
                list[1] = value;
            }

            function set(mapping(uint32 => uint32) storage list, uint32 value) internal {
                list[2] = value * 10;
            }
        }

        contract Test {
            mapping(uint32 => Price) prices;
            mapping(uint32 => uint32) amounts;

            function total() public returns (uint32) {
                Lib.set(prices, Price.wrap(3));
                Lib.set(amounts, 4);

                return Price.unwrap(prices[1]) * 1000 + amounts[2];
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "total", vec![]);
    assert_eq!(u32::from_val(&runtime.env, &res), 3040);
}
