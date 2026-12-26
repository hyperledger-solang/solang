// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
use solang::codegen::Options;
use solang::file_resolver::FileResolver;
use solang::{compile, Target};
use soroban_sdk::{IntoVal, TryFromVal, Val};
use std::ffi::OsStr;

fn build_multi_file(entry: &str, files: &[(&str, &str)]) -> SorobanEnv {
    let mut cache = FileResolver::default();
    for (name, src) in files {
        cache.set_file_contents(name, (*src).to_string());
    }
    let opt = inkwell::OptimizationLevel::Default;
    let (wasm, ns) = compile(
        OsStr::new(entry),
        &mut cache,
        Target::Soroban,
        &Options {
            opt_level: opt.into(),
            log_runtime_errors: true,
            log_prints: true,
            #[cfg(feature = "wasm_opt")]
            wasm_opt: Some(contract_build::OptimizationPasses::Z),
            soroban_version: None,
            ..Default::default()
        },
        vec!["unknown".to_string()],
        "0.0.1",
    );
    assert!(
        !ns.diagnostics.any_errors(),
        "unexpected compiler errors: {:?}",
        ns.diagnostics
    );
    assert!(!wasm.is_empty());
    SorobanEnv::new_with_contract(wasm[0].0.clone(), |_| {}).insert_diagnostics(ns.diagnostics)
}

#[test]
fn using_module_renamed_functions() {
    let runtime = build_multi_file(
        "c.sol",
        &[
            (
                "a.sol",
                r#"
                function f(uint64 x) pure returns (uint64) {
                    return x + 2;
                }
                function g(uint64 x) pure returns (uint64) {
                    return x + 8;
                }
                "#,
            ),
            (
                "b.sol",
                r#"
                import {f as g, g as f} from "a.sol";
                "#,
            ),
            (
                "c.sol",
                r#"
                import "b.sol" as M;
                using {M.g, M.f} for uint64;

                contract C {
                    function call_f(uint64 x) public pure returns (uint64) {
                        return x.f();
                    }

                    function call_g(uint64 y) public pure returns (uint64) {
                        return y.g();
                    }
                }
                "#,
            ),
        ],
    );

    let addr = runtime.contracts.last().unwrap();
    let res_f = runtime.invoke_contract(addr, "call_f", vec![1u64.into_val(&runtime.env)]);
    let res_g = runtime.invoke_contract(addr, "call_g", vec![1u64.into_val(&runtime.env)]);

    assert_eq!(u64::try_from_val(&runtime.env, &res_f).unwrap(), 9);
    assert_eq!(u64::try_from_val(&runtime.env, &res_g).unwrap(), 3);
}

#[test]
fn using_imported_aliased_function() {
    let runtime = build_multi_file(
        "b.sol",
        &[
            (
                "a.sol",
                r#"
                function inc(uint64 x) pure returns (uint64) {
                    return x + 1;
                }
                "#,
            ),
            (
                "b.sol",
                r#"
                import {inc as f} from "a.sol";
                import "a.sol" as A;
                using {A.inc, f} for uint64;

                contract C {
                    function run(uint64 x) public pure returns (uint64) {
                        return x.f() + x.inc();
                    }
                }
                "#,
            ),
        ],
    );

    let addr = runtime.contracts.last().unwrap();
    let res: Val = runtime.invoke_contract(addr, "run", vec![5u64.into_val(&runtime.env)]);
    assert_eq!(u64::try_from_val(&runtime.env, &res).unwrap(), 12);
}
