// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

// `super.f()` must call the closest base which defines `f`, not the most base one.
// The bases are abstract, since `build_solidity` deploys the first concrete contract.

fn call_u64(src: &str, function: &str) -> u64 {
    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, function, vec![]);
    u64::from_val(&runtime.env, &res)
}

// The order in which the contracts are declared must not matter.
#[test]
fn super_calls_parent_not_grandparent() {
    let a = r#"
abstract contract A {
    function v() public virtual returns (uint64) { return 1; }
}"#;
    let b = r#"
abstract contract B is A {
    function v() public virtual override returns (uint64) { return 2; }
}"#;
    let c = r#"
contract C is B {
    function v() public override returns (uint64) { return super.v() + 10; }
    function w() public returns (uint64) { return super.v() + 20; }
}"#;

    for src in [[a, b, c].concat(), [c, b, a].concat()] {
        assert_eq!(call_u64(&src, "v"), 12);
        assert_eq!(call_u64(&src, "w"), 22);
    }
}

#[test]
fn super_chain_visits_every_level() {
    let src = r#"
abstract contract A {
    function v() internal virtual returns (uint64) { return 1; }
}
abstract contract B is A {
    function v() internal virtual override returns (uint64) { return super.v() + 2; }
}
abstract contract C is B {
    function v() internal virtual override returns (uint64) { return super.v() + 4; }
}
contract D is C {
    function v() internal override returns (uint64) { return super.v() + 10; }
    function run() public returns (uint64) { return v(); }
}"#;

    assert_eq!(call_u64(src, "run"), 17);
}

#[test]
fn super_skips_base_without_definition() {
    let src = r#"
abstract contract A {
    function v() internal virtual returns (uint64) { return 1; }
    function only_a() internal returns (uint64) { return 5; }
}
abstract contract B is A {
    function v() internal virtual override returns (uint64) { return 2; }
}
abstract contract C is B {}
contract D is C {
    function run() public returns (uint64) { return super.v() * 10 + super.only_a(); }
}"#;

    assert_eq!(call_u64(src, "run"), 25);
}

// The override in the parent is not virtual itself.
#[test]
fn super_calls_non_virtual_override() {
    let src = r#"
abstract contract A {
    function v() internal virtual returns (uint64) { return 1; }
}
abstract contract B is A {
    function v() internal override returns (uint64) { return 2; }
}
contract C is B {
    function run() public returns (uint64) { return super.v() + 10; }
}"#;

    assert_eq!(call_u64(src, "run"), 12);
}

#[test]
fn super_resolves_overloads_and_named_arguments() {
    let runtime = build_solidity(
        r#"
abstract contract A {
    function v(uint64 x) internal virtual returns (uint64) { return x + 1; }
    function v(uint64 x, uint64 y) internal virtual returns (uint64) { return x + y; }
}
abstract contract B is A {
    function v(uint64 x) internal virtual override returns (uint64) { return x + 2; }
}
contract C is B {
    function one(uint64 a) public returns (uint64) { return super.v(a); }
    function named(uint64 a) public returns (uint64) { return super.v({x: a}); }
    function two(uint64 a) public returns (uint64) { return super.v(a, 100); }
}"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for (function, expected) in [("one", 9), ("named", 9), ("two", 107)] {
        let res = runtime.invoke_contract(addr, function, vec![7_u64.into_val(env)]);
        assert_eq!(u64::from_val(env, &res), expected, "{function}");
    }
}
