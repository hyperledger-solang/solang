// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{testutils::Address as _, Address, FromVal, IntoVal};

const ACCOUNT: &str = "GDRIX624OGPQEX264NY72UKOJQUASHU3PYKL6DDPGSTWXWJSBOTR6N7W";
const CONTRACT: &str = "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC";

/// An address literal used to work only as the initializer of a state variable. Everywhere else the
/// raw bytes of the strkey were used as the address, which aborted LLVM.
#[test]
fn address_literals() {
    let src = format!(
        r#"
contract C {{
    address constant TOKEN = address"{CONTRACT}";
    address persistent initialized = address"{ACCOUNT}";
    address persistent from_constructor;
    address persistent assigned;
    mapping(address => uint64) persistent balances;

    constructor() {{
        from_constructor = address"{ACCOUNT}";
    }}

    function literal() public pure returns (address) {{
        return address"{ACCOUNT}";
    }}

    function constant_address() public pure returns (address) {{
        return TOKEN;
    }}

    function is_token(address a) public pure returns (bool) {{
        return a == TOKEN;
    }}

    function state_variables() public returns (bool) {{
        assigned = address"{ACCOUNT}";
        return assigned == initialized && assigned == from_constructor;
    }}

    function pick(bool token) public pure returns (address) {{
        return token ? TOKEN : address"{ACCOUNT}";
    }}

    function same(address a, address b) internal pure returns (bool) {{
        return a == b;
    }}

    function argument(address a) public pure returns (bool) {{
        return same(a, address"{CONTRACT}");
    }}

    function mapping_key(address a) public returns (uint64) {{
        balances[TOKEN] = 7;
        return balances[a];
    }}
}}
        "#
    );
    let runtime = build_solidity(&src, |_| {});
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();
    let account = Address::from_str(env, ACCOUNT);
    let contract = Address::from_str(env, CONTRACT);
    let other = Address::generate(env);

    let res = runtime.invoke_contract(addr, "literal", vec![]);
    assert_eq!(Address::from_val(env, &res), account);
    let res = runtime.invoke_contract(addr, "constant_address", vec![]);
    assert_eq!(Address::from_val(env, &res), contract);
    let res = runtime.invoke_contract(addr, "state_variables", vec![]);
    assert!(bool::from_val(env, &res));

    for (token, expected) in [(true, &contract), (false, &account)] {
        let res = runtime.invoke_contract(addr, "pick", vec![token.into_val(env)]);
        assert_eq!(&Address::from_val(env, &res), expected);
    }

    for name in ["is_token", "argument"] {
        for (value, expected) in [(&contract, true), (&account, false), (&other, false)] {
            let res = runtime.invoke_contract(addr, name, vec![value.into_val(env)]);
            assert_eq!(bool::from_val(env, &res), expected, "{name}");
        }
    }

    for (key, expected) in [(&contract, 7u64), (&other, 0)] {
        let res = runtime.invoke_contract(addr, "mapping_key", vec![key.into_val(env)]);
        assert_eq!(u64::from_val(env, &res), expected);
    }
}

#[test]
fn require_auth_on_address_literal() {
    let src = format!(
        r#"
contract C {{
    address constant ADMIN = address"{ACCOUNT}";

    function admin_only() public returns (uint64) {{
        ADMIN.requireAuth();
        return 1;
    }}
}}
        "#
    );
    let runtime = build_solidity(&src, |env| env.env.mock_all_auths());
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "admin_only", vec![]);
    assert_eq!(u64::from_val(env, &res), 1);

    let auths = env.auths();
    assert_eq!(auths.len(), 1);
    assert_eq!(auths[0].0, Address::from_str(env, ACCOUNT));

    // Without the authorization of this address the call fails
    env.set_auths(&[]);
    runtime.invoke_contract_expect_error(addr, "admin_only", vec![]);
}

/// `abi.encode()` turned the address literal into a string.
#[test]
fn encoded_address_literal() {
    let callee = format!(
        r#"
contract Callee {{
    function check(address a, uint64 v) public returns (uint64) {{
        return a == address"{ACCOUNT}" ? v : 0;
    }}
}}
        "#
    );
    let mut runtime = build_solidity(&callee, |_| {});
    let callee = runtime.contracts.last().unwrap().clone();

    let caller = runtime.deploy_contract(&format!(
        r#"
interface ICallee {{
    function check(address a, uint64 v) external returns (uint64);
}}

contract Caller {{
    function encode() public returns (address, address) {{
        bytes memory data = abi.encode(address"{ACCOUNT}", address"{CONTRACT}");
        return abi.decode(data, (address, address));
    }}

    function external_call(address t) public returns (uint64) {{
        return ICallee(t).check(address"{ACCOUNT}", 5);
    }}

    function encode_call(address t) public returns (uint64) {{
        (bool ok, bytes memory ret) = t.call(abi.encodeCall(ICallee.check, (address"{ACCOUNT}", 6)));
        require(ok);
        return abi.decode(ret, (uint64));
    }}

    function named_call(address t) public returns (uint64) {{
        (bool ok, bytes memory ret) = t.call(abi.encode("check", address"{ACCOUNT}", uint64(7)));
        require(ok);
        return abi.decode(ret, (uint64));
    }}
}}
        "#
    ));
    let env = &runtime.env;

    let res = runtime.invoke_contract(&caller, "encode", vec![]);
    assert_eq!(
        <(Address, Address)>::from_val(env, &res),
        (
            Address::from_str(env, ACCOUNT),
            Address::from_str(env, CONTRACT)
        )
    );

    for (name, expected) in [("external_call", 5), ("encode_call", 6), ("named_call", 7)] {
        let res = runtime.invoke_contract(&caller, name, vec![callee.clone().into_val(env)]);
        assert_eq!(u64::from_val(env, &res), expected, "{name}");
    }
}
