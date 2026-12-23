// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, compile_soroban};
use solang_parser::diagnostics::Level;
use soroban_sdk::{FromVal, String};

/// Compile a function body which must be rejected with a single error, and return the error message
/// and the source text it points to.
fn rejected(body: &str) -> (std::string::String, std::string::String) {
    let src = format!(
        r#"contract C {{
    mapping(uint64 => address) owners;

    function f(address a, C c) public returns (string memory) {{
        {body}
    }}
}}"#
    );
    let ns = compile_soroban(&src);

    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();
    assert_eq!(errors.len(), 1, "{errors:?}");

    (
        errors[0].message.clone(),
        src[errors[0].loc.start()..errors[0].loc.end()].to_owned(),
    )
}

#[test]
fn format_address_rejected() {
    for (body, argument) in [
        (r#"return "{}".format(a);"#, "a"),
        (r#"return "{:x}".format(a);"#, "a"),
        (r#"print("owner {}".format(a)); return "";"#, "a"),
        // Read from storage this used to compile and print the raw handle.
        (r#"return "{}".format(owners[1]);"#, "owners[1]"),
    ] {
        let (message, location) = rejected(body);
        assert_eq!(
            message,
            "formatting a value of type 'address' is not supported on Soroban"
        );
        assert_eq!(location, argument);
    }
}

#[test]
fn format_contract_rejected() {
    let (message, location) = rejected(r#"return "{} {}".format(uint32(1), c);"#);
    assert_eq!(
        message,
        "formatting a value of type 'contract C' is not supported on Soroban"
    );
    assert_eq!(location, "c");
}

#[test]
fn format_other_types_still_compiles() {
    let runtime = build_solidity(
        r#"contract C {
    function f() public returns (string memory) {
        return "{} {:x} {}".format(uint32(102), uint32(255), true);
    }
}"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "f", vec![]);
    assert_eq!(
        String::from_val(&runtime.env, &res),
        String::from_str(&runtime.env, "102 0xff true")
    );
}
