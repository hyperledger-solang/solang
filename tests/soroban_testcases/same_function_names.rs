// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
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

/// Two files can have functions with the same name and parameters
#[test]
fn same_function_in_two_files() {
    let runtime = build_with_module(
        r#"function number() pure returns (uint32) {
            return 3;
        }

        function next() pure returns (uint32) {
            return number() + 1;
        }

        contract Base {
            function total() public virtual returns (uint32) {
                return next();
            }

            function last() public returns (uint32) {
                return number();
            }
        }"#,
        r#"import {Base, number as other_number} from "module.sol";

        function number() pure returns (uint32) {
            return 5;
        }

        function next() pure returns (uint32) {
            return number() + 2;
        }

        // `Base` has a function with this name
        function last() pure returns (uint32) {
            return 6;
        }

        function use_last() pure returns (uint32) {
            return last();
        }

        contract Test is Base {
            function total() public override returns (uint32) {
                return super.total() * 10000 + other_number() * 1000 + number() * 100 + next() * 10
                    + use_last();
            }
        }"#,
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "total", vec![]);
    assert_eq!(u32::from_val(env, &res), 43576);

    let res = runtime.invoke_contract(addr, "last", vec![]);
    assert_eq!(u32::from_val(env, &res), 3);
}
