// SPDX-License-Identifier: Apache-2.0

use crate::compile_soroban;
use solang_parser::diagnostics::Level;

fn errors(src: &str) -> Vec<String> {
    compile_soroban(src)
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .map(|diagnostic| diagnostic.message.clone())
        .collect()
}

#[test]
fn host_builtins_rejected_in_pure_functions() {
    for (body, access) in [
        ("a.requireAuth();", "reads from state"),
        ("a.requireAuthForArgs(a);", "reads from state"),
        ("auth.authAsCurrContract(a, \"f\", a);", "reads from state"),
        ("extendInstanceTtl(100, 1000);", "reads from state"),
        ("updateCurrentContractWasm(h);", "writes to state"),
        ("deployContract(h, h);", "writes to state"),
    ] {
        let src =
            format!("contract C {{ function f(address a, bytes32 h) public pure {{ {body} }} }}");

        assert_eq!(
            errors(&src),
            vec![format!(
                "function declared 'pure' but this expression {access}"
            )],
            "{body}"
        );
    }
}

#[test]
fn deploy_and_upgrade_rejected_in_view_functions() {
    for body in ["updateCurrentContractWasm(h);", "deployContract(h, h);"] {
        let src = format!("contract C {{ function f(bytes32 h) public view {{ {body} }} }}");

        assert_eq!(
            errors(&src),
            vec!["function declared 'view' but this expression writes to state"],
            "{body}"
        );
    }
}

#[test]
fn auth_and_instance_ttl_accepted_in_view_functions() {
    let src = r#"contract C {
        function check(address a) public view {
            a.requireAuth();
            a.requireAuthForArgs(a);
        }

        function ttl() public view returns (int64) {
            return extendInstanceTtl(100, 1000);
        }
    }"#;

    assert_eq!(errors(src), Vec::<String>::new());
}
