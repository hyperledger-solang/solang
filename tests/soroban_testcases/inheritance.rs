// SPDX-License-Identifier: Apache-2.0

use crate::{compile_soroban, SorobanEnv};
use soroban_sdk::{FromVal, Val};

// Regression test for issue #2153: a contract inheriting two base contracts
// that each declare a constructor and a public function panicked the compiler
// on the Soroban target.
#[test]
fn two_bases_with_constructors_and_public_functions_compile() {
    let ns = compile_soroban(
        r#"
        contract b {
            constructor() {}
            function f2() public {}
        }

        contract c {
            constructor() {}
            function f1() public {}
        }

        contract a is b, c {}
        "#,
    );

    assert!(!ns.diagnostics.any_errors());
}

#[test]
fn base_constructors_run_for_derived_contract_without_constructor() {
    let mut runtime = SorobanEnv::new();

    // The derived contract is declared first so that it is the contract
    // deployed by the test harness.
    let addr = runtime.deploy_contract(
        r#"
        contract a is b, c {}

        contract b {
            uint32 x;

            constructor() {
                x = 11;
            }

            function f2() public view returns (uint32) {
                return x;
            }
        }

        contract c {
            uint32 y;

            constructor() {
                y = 22;
            }

            function f1() public view returns (uint32) {
                return y;
            }
        }
        "#,
    );

    let f1_ret: Val = runtime.invoke_contract(&addr, "f1", vec![]);
    assert_eq!(u32::from_val(&runtime.env, &f1_ret), 22);

    let f2_ret: Val = runtime.invoke_contract(&addr, "f2", vec![]);
    assert_eq!(u32::from_val(&runtime.env, &f2_ret), 11);
}
