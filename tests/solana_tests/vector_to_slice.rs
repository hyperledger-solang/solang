// SPDX-License-Identifier: Apache-2.0

use crate::{build_solidity, BorshToken};
use num_bigint::BigInt;

#[test]
fn test_slice_in_phi() {
    let file = r#"
    contract c1 {
        function test() public returns (string) {
            string ast = "Hello!";
            string bst = "from Solang";

            while (ast == bst) {
                ast = string.concat(ast, "a");
            }

            return ast;
        }
    }
    "#;

    let mut vm = build_solidity(file);
    let data_account = vm.initialize_data_account();
    vm.function("new")
        .accounts(vec![("dataAccount", data_account)])
        .call();
    let returns = vm.function("test").call().unwrap();

    assert_eq!(returns, BorshToken::String(String::from("Hello!")));
}

#[test]
fn literal_in_conditional() {
    let file = r##"
    contract c1 {
        // https://github.com/hyperledger-solang/solang/issues/2055
        function color(uint8 y) public returns (string) {
            string pc = y == 22 ? "#8B4513" : "#a0522d";
            return string(abi.encodePacked(pc));
        }

        // https://github.com/hyperledger-solang/solang/issues/1774
        function loop() public returns (uint32) {
            uint32 rounds = 0;
            uint32 x = 0;
            string y = "";
            while (x < 3 || keccak256(abi.encodePacked(y)) == keccak256("1")) {
                if (x >= 3) y = "1";
                x += 1;
                rounds += 1;
                if (rounds > 5) break;
            }
            return rounds;
        }
    }
    "##;

    let mut vm = build_solidity(file);
    let data_account = vm.initialize_data_account();
    vm.function("new")
        .accounts(vec![("dataAccount", data_account)])
        .call();

    for (y, expected) in [(22, "#8B4513"), (23, "#a0522d")] {
        let returns = vm
            .function("color")
            .arguments(&[BorshToken::Uint {
                width: 8,
                value: BigInt::from(y),
            }])
            .call()
            .unwrap();

        assert_eq!(returns, BorshToken::String(String::from(expected)));
    }

    let returns = vm
        .function("loop")
        .accounts(vec![("systemProgram", [0; 32])])
        .call()
        .unwrap();

    assert_eq!(
        returns,
        BorshToken::Uint {
            width: 32,
            value: BigInt::from(3)
        }
    );
}
