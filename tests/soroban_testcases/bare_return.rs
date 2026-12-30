// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, compile_soroban};
use solang_parser::diagnostics::Level;
use soroban_sdk::{FromVal, IntoVal};

fn assert_bare_return_rejected(src: &str, no_returns: usize) {
    let ns = compile_soroban(src);

    let errors = ns
        .diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.level == Level::Error)
        .collect::<Vec<_>>();

    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(
        errors[0].message,
        format!("missing return value, {no_returns} return values expected")
    );
    assert_eq!(errors[0].loc.start(), src.find("return;").unwrap());
}

// https://github.com/hyperledger-solang/solang/issues/2004
#[test]
fn bare_return_with_unnamed_return_value_rejected() {
    assert_bare_return_rejected(
        r#"contract Test {
    function foo() public returns (uint64) {
        return;
    }
}"#,
        1,
    );

    // on one path only
    assert_bare_return_rejected(
        r#"contract Test {
    function foo(bool b) public returns (uint64) {
        if (b) {
            return;
        }
        return 1;
    }
}"#,
        1,
    );
}

#[test]
fn bare_return_with_named_return_value_rejected() {
    assert_bare_return_rejected(
        r#"contract Test {
    function foo(bool b) public returns (uint64 x) {
        x = 1;
        if (b) {
            return;
        }
        x = 2;
    }
}"#,
        1,
    );
}

#[test]
fn bare_return_with_several_return_values_rejected() {
    assert_bare_return_rejected(
        r#"contract Test {
    function foo() public returns (uint64, bool) {
        return;
    }
}"#,
        2,
    );
}

#[test]
fn bare_return_in_modifier_or_without_return_values_still_works() {
    let runtime = build_solidity(
        r#"contract Test {
    uint64 persistent count;

    // leaves the modifier, not the function
    modifier unless(bool skip) {
        if (skip) {
            return;
        }
        _;
    }

    function add(bool skip) public {
        if (skip) {
            return;
        }
        count += 1;
    }

    function add_with_modifier(bool skip) public unless(skip) {
        count += 10;
    }

    // the modifier returns the default value for the function
    function value(bool skip) public unless(skip) returns (uint64) {
        return 7;
    }

    function get() public view returns (uint64) {
        return count;
    }
}"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    for skip in [true, false] {
        runtime.invoke_contract(addr, "add", vec![skip.into_val(env)]);
        runtime.invoke_contract(addr, "add_with_modifier", vec![skip.into_val(env)]);
    }

    let count = runtime.invoke_contract(addr, "get", vec![]);
    assert_eq!(u64::from_val(env, &count), 11);

    for (skip, expected) in [(true, 0), (false, 7)] {
        let value = runtime.invoke_contract(addr, "value", vec![skip.into_val(env)]);
        assert_eq!(u64::from_val(env, &value), expected);
    }
}
