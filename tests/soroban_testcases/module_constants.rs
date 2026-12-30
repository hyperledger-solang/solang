// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
use solang::codegen::Options;
use solang::file_resolver::FileResolver;
use solang::{compile, Target};
use soroban_sdk::{FromVal, String};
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

/// Constants can be used with the name of the module, `import "file.sol" as Module;`
#[test]
fn constants() {
    let runtime = build_with_module(
        r#"uint32 constant LIMIT = 7;
        string constant NAME = "module";

        library Numbers {
            uint32 constant BASE = 5;
        }"#,
        r#"import "module.sol" as Module;

        uint32 constant NEXT = Module.LIMIT + 1;

        contract Test {
            struct Values {
                uint32 LIMIT;
            }

            uint32 state = Module.LIMIT * 2;

            function numbers() public returns (uint32) {
                return Module.LIMIT * 1000 + Module.Numbers.BASE * 100 + NEXT * 10 + state / 7;
            }

            function name() public returns (string memory) {
                return Module.NAME;
            }

            // The local variable is used, and not the module
            function local() public returns (uint32) {
                Values memory Module = Values(3);
                return Module.LIMIT;
            }
        }"#,
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "numbers", vec![]);
    assert_eq!(u32::from_val(env, &res), 7582);

    let res = runtime.invoke_contract(addr, "name", vec![]);
    assert_eq!(String::from_val(env, &res), String::from_str(env, "module"));

    let res = runtime.invoke_contract(addr, "local", vec![]);
    assert_eq!(u32::from_val(env, &res), 3);
}
