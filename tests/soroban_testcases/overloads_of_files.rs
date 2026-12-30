// SPDX-License-Identifier: Apache-2.0

use crate::SorobanEnv;
use solang::codegen::Options;
use solang::file_resolver::FileResolver;
use solang::{compile, Target};
use soroban_sdk::{testutils::Events, FromVal, IntoVal};
use std::ffi::OsStr;

/// The overloads of a function or an event can be in several files
#[test]
fn overloads_of_files() {
    let mut cache = FileResolver::default();

    cache.set_file_contents(
        "a.sol",
        r#"function size(uint32 value) pure returns (uint32) {
            return value + 1;
        }

        event Sent(uint32 amount);"#
            .to_string(),
    );

    cache.set_file_contents(
        "b.sol",
        r#"import {size} from "a.sol";

        function size(bool value) pure returns (uint32) {
            return value ? 100 : 200;
        }

        event Sent(uint32 amount, bool done);"#
            .to_string(),
    );

    cache.set_file_contents(
        "test.sol",
        r#"import "a.sol";
        import "b.sol";

        function size(string memory value) pure returns (uint32) {
            return uint32(bytes(value).length) * 1000;
        }

        contract Test {
            function sizes(uint32 value) public returns (uint32) {
                return size(value) + size(true) + size("abc");
            }

            function send(uint32 value) public returns (uint32) {
                emit Sent(value);
                emit Sent(value, true);

                return value;
            }
        }"#
        .to_string(),
    );

    let (wasm, ns) = compile(
        OsStr::new("test.sol"),
        &mut cache,
        Target::Soroban,
        &Options::default(),
        vec!["unknown".to_string()],
        "0.0.1",
    );

    assert!(!ns.diagnostics.any_errors(), "{:?}", ns.diagnostics);

    let runtime = SorobanEnv::new_with_contract(wasm[0].0.clone(), |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "sizes", vec![5u32.into_val(env)]);
    assert_eq!(u32::from_val(env, &res), 3106);

    runtime.invoke_contract(addr, "send", vec![5u32.into_val(env)]);
    assert_eq!(env.events().all().len(), 2);
}
