// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, SorobanEnv};
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, FromVal, IntoVal, Val};

const VAULT: &str = r#"contract vault {
    address holder;
    uint32 amount;
    int32 change;

    function set(address h, uint32 a, int32 c) public {
        holder = h;
        amount = a;
        change = c;
    }

    function owner() public view returns (address) {
        return holder;
    }

    function is_owner(address who) public view returns (bool) {
        return holder == who;
    }

    function weight() public view returns (uint32) {
        return amount;
    }

    function delta() public view returns (int32) {
        return change;
    }

    function join(uint32 first, uint32 second) public pure returns (uint32) {
        return first * 1000 + second;
    }
}"#;

const CALLER: &str = r#"interface Vault {
    function owner() external view returns (address);
    function is_owner(address who) external view returns (bool);
    function weight() external view returns (uint32);
    function delta() external view returns (int32);
    function join(uint32 first, uint32 second) external pure returns (uint32);
}

contract caller {
    function total(address a, address b) public view returns (uint32) {
        return Vault(a).weight() + Vault(b).weight();
    }

    function difference(address a, address b) public view returns (int32) {
        return Vault(a).delta() - Vault(b).delta();
    }

    function heavier(address a, address b) public view returns (bool) {
        return Vault(a).weight() > Vault(b).weight();
    }

    function same_owner(address a, address b) public view returns (bool) {
        return Vault(a).owner() == Vault(b).owner();
    }

    function both(address a, address b) public view returns (uint32, uint32) {
        return (Vault(a).weight(), Vault(b).weight());
    }

    // The results are arguments of another call
    function joined(address a, address b) public view returns (uint32) {
        return Vault(a).join(Vault(a).weight(), Vault(b).weight());
    }

    function owns(address a, address b) public view returns (bool) {
        return Vault(b).is_owner(Vault(a).owner());
    }
}"#;

struct Setup {
    runtime: SorobanEnv,
    caller: Address,
    a: Val,
    b: Val,
}

/// Deploys `caller` and two vaults with different owners. The first one has weight 7 and delta
/// -5, the second one has weight 100 and delta 20.
fn setup(caller: &str) -> Setup {
    let mut runtime = build_solidity(VAULT, |_| {});
    let a = runtime.contracts[0].clone();
    let b = runtime.deploy_contract(VAULT);
    let caller = runtime.deploy_contract(caller);
    let env = &runtime.env;

    for (vault, weight, delta) in [(&a, 7_u32, -5_i32), (&b, 100, 20)] {
        let args = vec![
            Address::generate(env).into_val(env),
            weight.into_val(env),
            delta.into_val(env),
        ];
        runtime.invoke_contract(vault, "set", args);
    }

    let (a, b) = (a.into_val(env), b.into_val(env));
    Setup {
        runtime,
        caller,
        a,
        b,
    }
}

impl Setup {
    fn call(&self, name: &str, args: std::vec::Vec<Val>) -> Val {
        self.runtime.invoke_contract(&self.caller, name, args)
    }
}

#[test]
fn arithmetic_on_two_results() {
    let s = setup(CALLER);
    let env = &s.runtime.env;

    let res = s.call("total", vec![s.a, s.b]);
    assert_eq!(u32::from_val(env, &res), 107);

    let res = s.call("difference", vec![s.a, s.b]);
    assert_eq!(i32::from_val(env, &res), -25);
}

#[test]
fn compare_two_results() {
    let s = setup(CALLER);
    let env = &s.runtime.env;

    let res = s.call("same_owner", vec![s.a, s.b]);
    assert!(!bool::from_val(env, &res));
    // Each call returns a new host object for the same address
    let res = s.call("same_owner", vec![s.a, s.a]);
    assert!(bool::from_val(env, &res));

    let res = s.call("heavier", vec![s.a, s.b]);
    assert!(!bool::from_val(env, &res));
    let res = s.call("heavier", vec![s.b, s.a]);
    assert!(bool::from_val(env, &res));
}

#[test]
fn return_two_results() {
    let s = setup(CALLER);

    let res = s.call("both", vec![s.a, s.b]);
    assert_eq!(<(u32, u32)>::from_val(&s.runtime.env, &res), (7, 100));
}

#[test]
fn results_as_arguments() {
    let s = setup(CALLER);
    let env = &s.runtime.env;

    let res = s.call("joined", vec![s.a, s.b]);
    assert_eq!(u32::from_val(env, &res), 7100);

    let res = s.call("owns", vec![s.a, s.a]);
    assert!(bool::from_val(env, &res));
    let res = s.call("owns", vec![s.a, s.b]);
    assert!(!bool::from_val(env, &res));
}

#[test]
fn second_call_in_a_branch() {
    let s = setup(
        r#"interface Vault {
            function weight() external view returns (uint32);
        }

        contract caller {
            function total(address a, address b, bool add) public view returns (uint32) {
                return Vault(a).weight() + (add ? Vault(b).weight() : 0);
            }
        }"#,
    );
    let env = &s.runtime.env;

    for (add, expected) in [(true, 107_u32), (false, 7)] {
        let res = s.call("total", vec![s.a, s.b, add.into_val(env)]);
        assert_eq!(u32::from_val(env, &res), expected);
    }
}
