// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

// On Soroban `abi.encodeCall` names the function in the payload instead of the EVM selector,
// so `address.call` can reach it. https://github.com/hyperledger-solang/solang/issues/2167

const CALLEE: &str = r#"contract token {
    uint64 total;

    function transfer(uint64 amount, uint64 times) public returns (uint64) {
        total += amount * times;
        return total;
    }

    function get() public view returns (uint64) {
        return total;
    }
}"#;

#[test]
fn encode_call_reaches_the_function() {
    let mut runtime = build_solidity(CALLEE, |_| {});

    let caller = runtime.deploy_contract(
        r#"interface IToken {
    function transfer(uint64 amount, uint64 times) external returns (uint64);
}

contract caller {
    function pay(address t, uint64 amount) public returns (uint64) {
        (bool ok, bytes ret) = t.call(abi.encodeCall(IToken.transfer, (amount, 3)));
        require(ok);
        return abi.decode(ret, (uint64));
    }
}"#,
    );

    let env = &runtime.env;
    let token = runtime.contracts.first().unwrap().clone();

    let res = runtime.invoke_contract(
        &caller,
        "pay",
        vec![token.into_val(env), 5_u64.into_val(env)],
    );
    assert_eq!(u64::from_val(env, &res), 15);

    let res = runtime.invoke_contract(
        &caller,
        "pay",
        vec![token.into_val(env), 2_u64.into_val(env)],
    );
    assert_eq!(u64::from_val(env, &res), 21);

    let res = runtime.invoke_contract(&token, "get", vec![]);
    assert_eq!(u64::from_val(env, &res), 21);
}

// `abi.encodeCall` and the hand-written `abi.encode("name", ...)` payload call the same
// function with the same arguments. (The payload bytes themselves hold host object handles,
// so they are compared by effect, not byte by byte.)
#[test]
fn encode_call_matches_encode_by_name() {
    let mut runtime = build_solidity(CALLEE, |_| {});

    let caller = runtime.deploy_contract(
        r#"interface IToken {
    function transfer(uint64 amount, uint64 times) external returns (uint64);
}

contract caller {
    function by_call(address t) public returns (uint64) {
        (bool ok, bytes ret) = t.call(abi.encodeCall(IToken.transfer, (4, 10)));
        require(ok);
        return abi.decode(ret, (uint64));
    }

    function by_name(address t) public returns (uint64) {
        (bool ok, bytes ret) = t.call(abi.encode("transfer", uint64(4), uint64(10)));
        require(ok);
        return abi.decode(ret, (uint64));
    }
}"#,
    );

    let env = &runtime.env;
    let token = runtime.contracts.first().unwrap().clone();

    let res = runtime.invoke_contract(&caller, "by_call", vec![token.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 40);

    let res = runtime.invoke_contract(&caller, "by_name", vec![token.into_val(env)]);
    assert_eq!(u64::from_val(env, &res), 80);
}
