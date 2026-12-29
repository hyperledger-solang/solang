// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, Val};

// The results are the ones of solc 0.8.30. The bases are abstract, since `build_solidity` deploys
// the first concrete contract.

fn check(src: &str, function: &str, expected: u64) {
    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let res: Val = runtime.invoke_contract(addr, function, vec![]);

    assert_eq!(u64::from_val(&runtime.env, &res), expected);
}

// `super` in B is C, although C is not a base of B
#[test]
fn super_calls_every_contract_of_a_diamond_once() {
    check(
        r#"
        abstract contract A {
            function f() public virtual returns (uint64) { return 1; }
        }
        abstract contract B is A {
            function f() public virtual override returns (uint64) { return super.f() * 10 + 2; }
        }
        abstract contract C is A {
            function f() public virtual override returns (uint64) { return super.f() * 10 + 3; }
        }
        contract D is C, B {
            function f() public override(C, B) returns (uint64) { return super.f() * 10 + 4; }
        }"#,
        "f",
        1324,
    );
}

// B does not have `f()` itself, and D has to override the ones of A and C
#[test]
fn super_calls_a_contract_which_is_not_a_base() {
    check(
        r#"
        abstract contract A {
            function f() internal virtual returns (uint64) { return 1; }
        }
        abstract contract B is A {
            function g() public returns (uint64) { return super.f(); }
        }
        abstract contract C is A {
            function f() internal virtual override returns (uint64) { return 2; }
        }
        contract D is C, B {
            function f() internal override(A, C) returns (uint64) { return 3; }
        }"#,
        "g",
        2,
    );
}

// The same contract can have a different `super` in each derived contract
#[test]
fn super_depends_on_the_derived_contract() {
    let bases = r#"
        abstract contract A {
            function f() internal virtual returns (uint64) { return 1; }
        }
        abstract contract B is A {
            function f() internal virtual override returns (uint64) { return super.f() * 10 + 2; }
        }
        abstract contract C is A {
            function f() internal virtual override returns (uint64) { return super.f() * 10 + 3; }
        }"#;

    for (contract, expected) in [
        (
            "contract D is B { function g() public returns (uint64) { return f(); } }",
            12,
        ),
        (
            r#"contract D is B, C {
                function f() internal override(B, C) returns (uint64) { return super.f(); }
                function g() public returns (uint64) { return f(); }
            }"#,
            123,
        ),
        (
            r#"contract D is C, B {
                function f() internal override(B, C) returns (uint64) { return super.f(); }
                function g() public returns (uint64) { return f(); }
            }"#,
            132,
        ),
    ] {
        check(&format!("{bases}{contract}"), "g", expected);
    }
}

#[test]
fn super_with_named_arguments_parentheses_and_in_constructors() {
    check(
        r#"
        abstract contract A {
            uint64 n;
            constructor() { n = f(1, 2); }
            function f(uint64 x, uint64 y) internal virtual returns (uint64) { return x * 10 + y; }
        }
        abstract contract B is A {
            constructor() { n = n * 1000 + super.f(3, 4); }
            function f(uint64 x, uint64 y) internal virtual override returns (uint64) {
                return super.f({y: x, x: y}) + 1;
            }
        }
        abstract contract C is A {
            constructor() { n = n * 1000 + super.f(5, 6); }
            function f(uint64 x, uint64 y) internal virtual override returns (uint64) {
                return ((super).f)(x + 1, y) * 2;
            }
        }
        contract D is B, C {
            constructor() {}
            function f(uint64 x, uint64 y) internal override(B, C) returns (uint64) {
                return ((super)).f({x: x, y: y}) + 5;
            }
            function g() public returns (uint64) { return n; }
        }"#,
        "g",
        // The constructors of A, B and C, in this order: f(1, 2), A.f(3, 4) and B.f(5, 6)
        51_034_066,
    );
}

// https://github.com/hyperledger-solang/solang/issues/1561
#[test]
fn override_list_has_only_the_contracts_overridden_directly() {
    check(
        r#"
        interface I {
            function f(uint64 x) external view returns (uint64);
        }
        abstract contract A is I {
            function f(uint64 x) public view virtual returns (uint64) { return x; }
        }
        abstract contract B is A {
            function f(uint64 x) public view virtual override(A) returns (uint64) {
                return super.f(x) + 1;
            }
        }
        contract C is B {
            function f(uint64 x) public view override(B) returns (uint64) {
                return super.f(x) + 2;
            }
            function g() public view returns (uint64) { return f(4); }
        }"#,
        "g",
        7,
    );
}

// A, B and C are not related, so that D has to override all of them, but E overrides only B
#[test]
fn unrelated_contracts_with_the_same_function() {
    check(
        r#"
        abstract contract A {
            function f() public virtual returns (uint64) { return 1; }
        }
        abstract contract B {
            function f() public virtual returns (uint64) { return 2; }
        }
        abstract contract C {
            function f() public virtual returns (uint64);
        }
        abstract contract E is B {
            function f() public virtual override returns (uint64) { return super.f() + 10; }
        }
        contract D is A, C, E {
            function f() public override(A, C, E) returns (uint64) {
                return super.f() * 100 + A.f();
            }
        }"#,
        "f",
        1201,
    );
}

#[test]
fn modifiers_and_public_variables_override_too() {
    let src = r#"
        abstract contract A {
            uint64 n;
            modifier m() virtual { n = n * 10 + 1; _; }
            function v() external view virtual returns (uint64) { return 7; }
        }
        abstract contract B is A {
            modifier m() virtual override { n = n * 10 + 2; _; }
        }
        abstract contract C is A {
            modifier m() virtual override(A) { n = n * 10 + 3; _; }
            function v() external view virtual override returns (uint64) { return 8; }
        }
        contract D is B, C {
            uint64 public override(A, C) v = 9;
            modifier m() override(B, C) { n = n * 10 + 4; _; }
            function h() internal m {}
            function f() public returns (uint64) { h(); return n; }
        }"#;

    check(src, "f", 4);
    check(src, "v", 9);
}

// The way hooks of tokens are extended in the OpenZeppelin contracts
#[test]
fn token_with_extensions() {
    let src = r#"
        abstract contract Token {
            mapping(uint64 => uint64) balances;
            uint64 supply;

            function update(uint64 from, uint64 to, uint64 value) internal virtual {
                if (from == 0) { supply += value; } else { balances[from] -= value; }
                balances[to] += value;
            }
        }
        abstract contract Pausable is Token {
            bool paused;

            function update(uint64 from, uint64 to, uint64 value) internal virtual override {
                require(!paused, "paused");
                super.update(from, to, value);
            }
        }
        abstract contract Votes is Token {
            mapping(uint64 => uint64) votes;

            function update(uint64 from, uint64 to, uint64 value) internal virtual override {
                super.update(from, to, value);
                if (from != 0) { votes[from] -= value; }
                votes[to] += value;
            }
        }
        contract MyToken is Pausable, Votes {
            function update(uint64 from, uint64 to, uint64 value)
                internal
                override(Pausable, Votes)
            {
                super.update(from, to, value);
            }
            function run() public returns (uint64) {
                update(0, 1, 50);
                update(1, 2, 20);
                return balances[1] * 1000000 + balances[2] * 10000 + votes[1] * 100 + votes[2];
            }
            function pause() public returns (uint64) { paused = true; return 1; }
            function mint() public { update(0, 1, 5); }
        }"#;

    check(src, "run", 30_203_020);

    // the hook of Pausable is called, although it is not the last one in the list
    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "mint", vec![]);
    runtime.invoke_contract(addr, "pause", vec![]);
    runtime.invoke_contract_expect_error(addr, "mint", vec![]);
}
