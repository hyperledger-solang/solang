// SPDX-License-Identifier: Apache-2.0
use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, Symbol, Val};

#[test]
fn dynamic_internal_function_calls_on_soroban() {
    let src = r#"contract C {
        uint64 public x;
        function set_x(uint64 v) internal { x = v; }
        function add(uint64 a, uint64 b) internal pure returns (uint64) { return a + b; }
        function pair(uint64 a, uint64 b) internal pure returns (uint64, uint64) { return (a + 1, b + 2); }

        function call_void(uint64 v) public returns (uint64) {
            function(uint64) internal f = set_x;
            f(v);
            return x;
        }
        function call_one(uint64 a, uint64 b) public pure returns (uint64) {
            function(uint64, uint64) internal pure returns (uint64) f = add;
            return f(a, b);
        }
        function call_one_ignored(uint64 a, uint64 b) public pure returns (uint64) {
            function(uint64, uint64) internal pure returns (uint64) f = add;
            f(a, b);
            return 99;
        }
        function call_multi(uint64 a, uint64 b) public pure returns (uint64) {
            function(uint64, uint64) internal pure returns (uint64, uint64) f = pair;
            (uint64 p, uint64 q) = f(a, b);
            return p + q;
        }
        function call_uninit() public {
            function() internal f;
            f();
        }
    }"#;

    let rt = build_solidity(src, |_| {});
    let a = &rt.contracts[0];
    let e = &rt.env;
    assert_eq!(
        u64::from_val(
            e,
            &rt.invoke_contract(a, "call_void", vec![42u64.into_val(e)])
        ),
        42
    );
    assert_eq!(
        u64::from_val(
            e,
            &rt.invoke_contract(a, "call_one", vec![7u64.into_val(e), 5u64.into_val(e)])
        ),
        12
    );
    assert_eq!(
        u64::from_val(
            e,
            &rt.invoke_contract(
                a,
                "call_one_ignored",
                vec![1u64.into_val(e), 2u64.into_val(e)]
            )
        ),
        99
    );
    assert_eq!(
        u64::from_val(
            e,
            &rt.invoke_contract(a, "call_multi", vec![10u64.into_val(e), 20u64.into_val(e)])
        ),
        33
    );
    assert!(e
        .try_invoke_contract::<Val, Val>(a, &Symbol::new(e, "call_uninit"), soroban_sdk::vec![e])
        .is_err());
}
