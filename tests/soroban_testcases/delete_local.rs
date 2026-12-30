// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use solang::codegen::Options;
use solang::file_resolver::FileResolver;
use solang::sema::ast::Namespace;
use solang::{compile, Target};
use solang_parser::diagnostics::Level;
use soroban_sdk::{testutils::Address as _, Address, FromVal, IntoVal, TryFromVal, U256};
use std::ffi::OsStr;

fn compile_soroban(src: &str) -> Namespace {
    let tmp_file = OsStr::new("test.sol");
    let mut cache = FileResolver::default();
    cache.set_file_contents(tmp_file.to_str().unwrap(), src.to_string());
    let opt = inkwell::OptimizationLevel::Default;

    let (_, ns) = compile(
        tmp_file,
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
        std::vec!["unknown".to_string()],
        "0.0.1",
    );

    ns
}

// from sorobench: variables/delete_locals.sol
// `delete v` used to drop the rest of the function, so it returned (0, 0)
#[test]
fn delete_local_keeps_other_locals() {
    let runtime = build_solidity(
        r#"contract test {
    function delLocal() public returns (uint res1, uint res2) {
        uint v = 5;
        uint w = 6;
        uint x = 7;
        delete v;
        res1 = w;
        res2 = x;
    }
}"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, "delLocal", vec![]);
    let res = soroban_sdk::Vec::<U256>::try_from_val(&runtime.env, &res).unwrap();

    assert_eq!(res.get(0).unwrap(), U256::from_u32(&runtime.env, 6));
    assert_eq!(res.get(1).unwrap(), U256::from_u32(&runtime.env, 7));
}

// from sorobench: variables/delete_local.sol (used to crash in LLVM)
#[test]
fn delete_local_returns_default() {
    let runtime = build_solidity(
        r#"contract test {
    function delLocal() public returns (uint res) {
        uint v = 5;
        delete v;
        res = v;
    }
}"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, "delLocal", vec![]);

    assert_eq!(
        U256::from_val(&runtime.env, &res),
        U256::from_u32(&runtime.env, 0)
    );
}

// `delete` resets each value type to its default, and code after it still runs
#[test]
fn delete_local_resets_to_default() {
    let runtime = build_solidity(
        r#"contract test {
    enum Color { Red, Green, Blue }

    function int_value(int64 a) public returns (int64) {
        int64 v = a;
        delete v;
        return v + 1;
    }

    function bool_value(bool a) public returns (bool) {
        bool v = a;
        delete v;
        return v;
    }

    function enum_value() public returns (uint64) {
        Color c = Color.Blue;
        delete c;
        return uint64(c);
    }

    function bytes_value() public returns (bool) {
        bytes4 b = 0x01020304;
        delete b;
        return b == 0x00000000;
    }

    function address_value(address a) public returns (address) {
        address v = a;
        delete v;
        v = a;
        return v;
    }

    function in_loop(uint64 n) public returns (uint64 total) {
        for (uint64 i = 0; i < n; i++) {
            uint64 t = i;
            delete t;
            total += t + 1;
        }
    }
}"#,
        |_| {},
    );

    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "int_value", vec![(-9_i64).into_val(env)]);
    assert_eq!(i64::from_val(env, &res), 1);

    let res = runtime.invoke_contract(addr, "bool_value", vec![true.into_val(env)]);
    assert!(!bool::from_val(env, &res));

    let res = runtime.invoke_contract(addr, "enum_value", vec![]);
    assert_eq!(u64::from_val(env, &res), 0);

    let res = runtime.invoke_contract(addr, "bytes_value", vec![]);
    assert!(bool::from_val(env, &res));

    let a = Address::generate(env);
    let res = runtime.invoke_contract(addr, "address_value", vec![a.clone().into_val(env)]);
    assert_eq!(Address::from_val(env, &res), a);

    let res = runtime.invoke_contract(addr, "in_loop", vec![4_u64.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 4);
}

// anything else is a compile error, instead of silently dropping the rest of the function
#[test]
fn delete_unsupported_is_an_error() {
    for (src, at) in [
        (
            r#"contract test {
    function f() public returns (uint64) {
        uint64[] memory a = new uint64[](2);
        delete a;
        return 1;
    }
}"#,
            "delete a;",
        ),
        (
            r#"contract test {
    function f() public returns (uint64) {
        delete 102;
        return 1;
    }
}"#,
            "delete 102;",
        ),
    ] {
        let ns = compile_soroban(src);
        let errors = ns
            .diagnostics
            .iter()
            .filter(|diagnostic| diagnostic.level == Level::Error)
            .collect::<Vec<_>>();

        assert_eq!(errors.len(), 1, "{errors:?}");
        assert_eq!(
            errors[0].message,
            "'delete' is only supported on storage variables and on local variables of value type"
        );
        assert_eq!(errors[0].loc.start(), src.find(at).unwrap());
    }
}
