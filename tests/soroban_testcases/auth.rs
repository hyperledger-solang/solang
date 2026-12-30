// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, compile_target, AUTH_TOKEN};
use solang::Target;
use soroban_sdk::{
    symbol_short,
    testutils::{Address as _, AuthorizedFunction, AuthorizedInvocation, MockAuth, MockAuthInvoke},
    Address, IntoVal, Val,
};

#[test]
fn require_auth() {
    let runtime = build_solidity(
        r#"contract auth {

    address public owner = address"GDRIX624OGPQEX264NY72UKOJQUASHU3PYKL6DDPGSTWXWJSBOTR6N7W";

 
    uint64 public instance counter = 20;

    function increment() public returns (uint64) {

        owner.requireAuth();

        counter = counter + 1;

        return counter;
       
    }
} "#,
        |_| {},
    );

    runtime.env.mock_all_auths();

    let authed_addr = Address::from_str(
        &runtime.env,
        "GDRIX624OGPQEX264NY72UKOJQUASHU3PYKL6DDPGSTWXWJSBOTR6N7W",
    );

    let addr = runtime.contracts.first().unwrap();
    let res = runtime.invoke_contract(addr, "increment", vec![]);
    let expected: Val = 21_u64.into_val(&runtime.env);

    assert!(expected.shallow_eq(&res));

    let auths = runtime.env.auths();

    let authed_invokation = AuthorizedInvocation {
        function: AuthorizedFunction::Contract((
            addr.clone(),
            symbol_short!("increment"),
            soroban_sdk::vec![&runtime.env],
        )),
        sub_invocations: vec![],
    };

    assert_eq!(auths, vec![(authed_addr.clone(), authed_invokation)]);
}

/// This is a demo of a deeper chain of cross contract calls.
/// A -> B -> C. The auth_as_curr_contract only takes the C contract invokation
/// Because the B call is authorized by default.
/// A soroban example could be found at: https://github.com/stellar/soroban-examples/blob/main/deep_contract_auth/src/lib.rs
#[test]
fn auth_as_curr_contract() {
    let mut runtime = build_solidity(
        r#"contract a {
    function call_b (address b, address c) public returns (uint64) {
        address addr = address(this);
        // authorize contract c to be called, with function name "get_num" and "a" as an arg.
        // get_num calls a.require_auth()
        auth.authAsCurrContract(c, "get_num", addr);
        bytes payload = abi.encode("increment", addr, c);
        (bool suc, bytes returndata) = b.call(payload);
        uint64 result = abi.decode(returndata, (uint64));
        return result;
    }
}"#,
        |_| {},
    );

    let b = runtime.deploy_contract(
        r#"contract b {
 
    uint64 public instance counter = 20;

    function increment(address a, address c) public returns (uint64) {

        a.requireAuth();
        bytes payload = abi.encode("get_num", a);
        (bool suc, bytes returndata) = c.call(payload);
        uint64 result = abi.decode(returndata, (uint64));

        counter = counter + 2;

        return counter;
       
    }
} "#,
    );

    let c = runtime.deploy_contract(
        r#"contract c {
    function get_num(address a) public returns (uint64) {
        a.requireAuth();
        return 2;
    }
}"#,
    );

    // same as a, but with the auth_as_curr_contract line commented out.
    let a_invalid = runtime.deploy_contract(
        r#"contract a {
    function call_b (address b, address c) public returns (uint64) {
        address addr = address(this);
        // authorize contract c to be called, with function name "get_num" and "a" as an arg.
        // get_num calls a.require_auth()
        // auth.authAsCurrContract(c, "get_num", addr);
        bytes payload = abi.encode("increment", addr, c);
        (bool suc, bytes returndata) = b.call(payload);
        uint64 result = abi.decode(returndata, (uint64));
        return result;
    }
}"#,
    );

    let a = &runtime.contracts[0];

    let ret = runtime.invoke_contract(
        a,
        "call_b",
        vec![b.into_val(&runtime.env), c.into_val(&runtime.env)],
    );

    let expected: Val = 22_u64.into_val(&runtime.env);

    assert!(expected.shallow_eq(&ret));

    let errors = runtime.invoke_contract_expect_error(
        &a_invalid,
        "call_b",
        vec![b.into_val(&runtime.env), c.into_val(&runtime.env)],
    );

    assert!(errors[0].contains("Failed Diagnostic Event (not emitted)] contract:CAJXGFIU32R2SF4BVXV2EB2XSSUPUBQMNXWJWB5GYS7WE76TFPPR7Q7P, topics:[log], data:[\"VM call trapped with HostError\", get_num, Error(Auth, InvalidAction)"))
}

#[test]
fn auth_as_curr_contract_chained_call_is_rejected() {
    let ns = compile_target(
        r#"contract Test {
            function call_b(address c) public returns (uint64) {
                auth.authAsCurrContract(c, "get_num", c)(c);
                return 1;
            }
        }"#,
        Target::Soroban,
    );

    assert!(ns
        .diagnostics
        .iter()
        .any(|diagnostic| diagnostic.message == "expression is not a function"));
}

#[test]
fn auth_as_curr_contract_rejects_non_literal_fn_name() {
    use solang::codegen::Options;
    use solang::file_resolver::FileResolver;
    use solang::{compile, Target};
    use solang_parser::diagnostics::Level;
    use std::ffi::OsStr;

    // The function name becomes a Soroban Symbol in the auth context, so a
    // runtime string cannot be accepted; this used to crash the compiler
    // in codegen instead of producing a diagnostic.
    let src = r#"contract C {
        function f(address c, string memory name, address addr) public {
            auth.authAsCurrContract(c, name, addr);
        }
    }"#;

    let tmp_file = OsStr::new("test.sol");
    let mut cache = FileResolver::default();
    cache.set_file_contents(tmp_file.to_str().unwrap(), src.to_string());

    let (_, ns) = compile(
        tmp_file,
        &mut cache,
        Target::Soroban,
        &Options {
            opt_level: inkwell::OptimizationLevel::Default.into(),
            log_runtime_errors: true,
            log_prints: true,
            #[cfg(feature = "wasm_opt")]
            wasm_opt: Some(contract_build::OptimizationPasses::Z),
            soroban_version: None,
            ..Default::default()
        },
        vec!["unknown".to_string()],
        "0.0.1",
    );

    let errors = ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .map(|d| d.message.as_str())
        .collect::<Vec<_>>();

    assert_eq!(
        errors,
        vec!["authAsCurrContract function name must be a string literal"]
    );
}

/// The signer authorizes a function of `payer` and, below it, the `transfer` that it makes. The
/// host matches this tree with the actual calls, so `transfer` must have the symbol a wallet signs.
#[test]
fn nested_call_matches_signed_authorization() {
    let mut runtime = build_solidity(
        r#"interface IToken {
    function transfer(address from, address to, int128 amount) external;
}

contract payer {
    function by_name(address token, address from, address to, int128 amount) public {
        from.requireAuth();
        token.call(abi.encode("transfer", from, to, amount));
    }

    function by_encode_call(address token, address from, address to, int128 amount) public {
        from.requireAuth();
        token.call(abi.encodeCall(IToken.transfer, (from, to, amount)));
    }

    function by_interface(address token, address from, address to, int128 amount) public {
        from.requireAuth();
        IToken(token).transfer(from, to, amount);
    }
}"#,
        |_| {},
    );
    let token = runtime.deploy_contract(AUTH_TOKEN);
    let payer = runtime.contracts[0].clone();
    let env = &runtime.env;
    let from = Address::generate(env);
    let to = Address::generate(env);

    for fn_name in ["by_name", "by_encode_call", "by_interface"] {
        let transfer = MockAuthInvoke {
            contract: &token,
            fn_name: "transfer",
            args: (from.clone(), to.clone(), 40_i128).into_val(env),
            sub_invokes: &[],
        };
        env.mock_auths(&[MockAuth {
            address: &from,
            invoke: &MockAuthInvoke {
                contract: &payer,
                fn_name,
                args: (token.clone(), from.clone(), to.clone(), 40_i128).into_val(env),
                sub_invokes: &[transfer],
            },
        }]);

        runtime.invoke_contract(
            &payer,
            fn_name,
            vec![
                token.into_val(env),
                from.into_val(env),
                to.into_val(env),
                40_i128.into_val(env),
            ],
        );
    }
}
