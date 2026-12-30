/// SPDX-License-Identifier: Apache-2.0
use crate::build_solidity;
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, FromVal, IntoVal, String as SString, U256};

const CONTRACT: &str = r#"
contract guestbook {
    mapping(address => string) public persistent messages;
    mapping(address => bool) public persistent signed;
    uint public instance total_signatures;

    event Signed(address indexed signer, string message);
    event Removed(address indexed signer);

    function sign(address signer, string memory message) public {
        signer.requireAuth();
        require(bytes(message).length > 0, "empty message");

        if (!signed[signer]) {
            signed[signer] = true;
            total_signatures += 1;
        }
        messages[signer] = message;
        emit Signed(signer, message);
    }

    function get_message(address signer) public view returns (string memory) {
        require(signed[signer], "not signed");
        return messages[signer];
    }

    function remove(address signer) public {
        signer.requireAuth();
        require(signed[signer], "not signed");

        delete messages[signer];
        delete signed[signer];
        total_signatures -= 1;
        emit Removed(signer);
    }
}
"#;

#[test]
fn example_guestbook_sign_read_update_remove() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let contract = runtime.contracts.last().unwrap().clone();
    runtime.env.mock_all_auths();
    let signer = Address::generate(&runtime.env);

    runtime.invoke_contract(
        &contract,
        "sign",
        vec![
            signer.clone().into_val(&runtime.env),
            SString::from_str(&runtime.env, "hello").into_val(&runtime.env),
        ],
    );

    let message = runtime.invoke_contract(
        &contract,
        "get_message",
        vec![signer.clone().into_val(&runtime.env)],
    );
    let message = SString::from_val(&runtime.env, &message);
    assert_eq!(message, SString::from_str(&runtime.env, "hello"));

    let total = runtime.invoke_contract(&contract, "total_signatures", vec![]);
    let total = U256::from_val(&runtime.env, &total);
    assert_eq!(total, U256::from_u128(&runtime.env, 1));

    runtime.invoke_contract(
        &contract,
        "sign",
        vec![
            signer.clone().into_val(&runtime.env),
            SString::from_str(&runtime.env, "updated").into_val(&runtime.env),
        ],
    );

    let total = runtime.invoke_contract(&contract, "total_signatures", vec![]);
    let total = U256::from_val(&runtime.env, &total);
    assert_eq!(total, U256::from_u128(&runtime.env, 1));

    runtime.invoke_contract(
        &contract,
        "remove",
        vec![signer.clone().into_val(&runtime.env)],
    );

    let signed = runtime.invoke_contract(
        &contract,
        "signed",
        vec![signer.clone().into_val(&runtime.env)],
    );
    let signed = bool::from_val(&runtime.env, &signed);
    assert!(!signed);

    let total = runtime.invoke_contract(&contract, "total_signatures", vec![]);
    let total = U256::from_val(&runtime.env, &total);
    assert_eq!(total, U256::from_u128(&runtime.env, 0));
}

#[test]
#[should_panic]
fn example_guestbook_remove_without_signer_auth_fails() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let contract = runtime.contracts.last().unwrap().clone();
    runtime.env.mock_all_auths();
    let signer = Address::generate(&runtime.env);

    runtime.invoke_contract(
        &contract,
        "sign",
        vec![
            signer.clone().into_val(&runtime.env),
            SString::from_str(&runtime.env, "hello").into_val(&runtime.env),
        ],
    );

    runtime.env.set_auths(&[]);
    runtime.invoke_contract(
        &contract,
        "remove",
        vec![signer.clone().into_val(&runtime.env)],
    );
}

#[test]
#[should_panic]
fn example_guestbook_empty_message_fails() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let contract = runtime.contracts.last().unwrap().clone();
    runtime.env.mock_all_auths();
    let signer = Address::generate(&runtime.env);

    runtime.invoke_contract(
        &contract,
        "sign",
        vec![
            signer.clone().into_val(&runtime.env),
            SString::from_str(&runtime.env, "").into_val(&runtime.env),
        ],
    );
}

#[test]
#[should_panic]
fn example_guestbook_read_unknown_signer_fails() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let contract = runtime.contracts.last().unwrap().clone();
    let signer = Address::generate(&runtime.env);

    runtime.invoke_contract(
        &contract,
        "get_message",
        vec![signer.clone().into_val(&runtime.env)],
    );
}
