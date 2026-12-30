// SPDX-License-Identifier: Apache-2.0
use crate::{build_solidity, compile_soroban};
use solang_parser::diagnostics::Level;
use soroban_sdk::{FromVal, IntoVal, Symbol, Val};

#[test]
fn ternary_literal_overflow_reverts() {
    let src = r#"contract C {
        function g() public pure returns (uint16 a) {
            bool t = true;
            bool f = false;
            a = (t ? 63 : 255) + (f ? 63 : 255);
        }
        function ok_fit(bool c) public pure returns (uint16) { return (c ? 63 : 100) + (c ? 1 : 2); }
        function mixed(bool c) public pure returns (int8) { return c ? -1 : 1; }
        function wide(bool c) public pure returns (uint16) { return (c ? 63 : 256) + (c ? 0 : 255); }
    }"#;
    let ns = compile_soroban(src);
    assert!(
        !ns.diagnostics.iter().any(|d| d.level == Level::Error),
        "{:?}",
        ns.diagnostics
    );
    let rt = build_solidity(src, |_| {});
    let (a, e) = (rt.contracts.last().unwrap(), &rt.env);
    assert!(e
        .try_invoke_contract::<Val, Val>(a, &Symbol::new(e, "g"), soroban_sdk::vec![e])
        .is_err());
    assert_eq!(
        u32::from_val(e, &rt.invoke_contract(a, "ok_fit", vec![true.into_val(e)])),
        64
    );
    assert_eq!(
        u32::from_val(e, &rt.invoke_contract(a, "ok_fit", vec![false.into_val(e)])),
        102
    );
    assert_eq!(
        i32::from_val(e, &rt.invoke_contract(a, "mixed", vec![true.into_val(e)])),
        -1
    );
    assert_eq!(
        i32::from_val(e, &rt.invoke_contract(a, "mixed", vec![false.into_val(e)])),
        1
    );
    assert_eq!(
        u32::from_val(e, &rt.invoke_contract(a, "wide", vec![false.into_val(e)])),
        511
    );

    let h_src = "contract H { function h() public pure returns (uint16 b) { b = (true ? 63 : 255) + (false ? 63 : 255); } }";
    let h_ns = compile_soroban(h_src);
    let h_errs: Vec<_> = h_ns
        .diagnostics
        .iter()
        .filter(|d| d.level == Level::Error)
        .collect();
    println!("h_errs={h_errs:?}");
    if h_errs.is_empty() {
        let hrt = build_solidity(h_src, |_| {});
        let (ha, he) = (hrt.contracts.last().unwrap(), &hrt.env);
        assert!(he
            .try_invoke_contract::<Val, Val>(ha, &Symbol::new(he, "h"), soroban_sdk::vec![he])
            .is_err());
    }
}
