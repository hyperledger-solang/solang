// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::testutils::Address as _;
use soroban_sdk::{Address, Bytes, BytesN, FromVal, IntoVal, String as SString, Vec as SVec};

const CONTRACT: &str = r#"
    type MyU64 is uint64;
    type MyBytes4 is bytes4;

    contract DeletedStorageDefaults {
        string public persistent s = "hello";
        bytes public persistent b = hex"deadbeef";
        bytes4 public persistent b4 = hex"01020304";
        bytes32 public persistent b32 = hex"ff000000000000000000000000000000000000000000000000000000000000aa";
        address public persistent a;
        MyU64 public persistent u = MyU64.wrap(42);
        MyBytes4 public persistent mb4 = MyBytes4.wrap(hex"11223344");
        uint64[] public persistent arr;

        function clear_string() public { delete s; }
        function set_string(string memory v) public { s = v; }
        function read_string_plain() public view returns (string memory) { return s; }
        function read_string_with_arg(string memory) public view returns (string memory) {
            return s;
        }

        function clear_bytes() public {
            delete b;
            delete b4;
            delete b32;
        }
        function set_bytes(bytes memory v) public { b = v; }
        function read_bytes_plain() public view returns (bytes memory) { return b; }
        function read_bytes_with_arg(bytes memory) public view returns (bytes memory) {
            return b;
        }
        function read_b4_plain() public view returns (bytes4) { return b4; }
        function read_b4_with_arg(bytes4) public view returns (bytes4) { return b4; }
        function read_b32_plain() public view returns (bytes32) { return b32; }

        function set_addr(address v) public { a = v; }
        function clear_addr() public { delete a; }
        function read_addr_plain() public view returns (address) { return a; }
        function read_addr_with_arg(address) public view returns (address) { return a; }
        function equals_addr(address other) public view returns (bool) { return a == other; }

        function push_arr(uint64 v) public { arr.push(v); }
        function clear_udvt_and_arr() public {
            delete u;
            delete mb4;
            delete arr;
        }
        function read_u() public view returns (uint64) { return MyU64.unwrap(u); }
        function read_mb4() public view returns (bytes4) { return MyBytes4.unwrap(mb4); }
        function read_arr() public view returns (uint64[] memory) { return arr; }
    }
"#;

#[test]
fn deleted_string_returns_empty_without_leaking_arg() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "read_string_plain", vec![]);
    assert_eq!(
        SString::from_val(env, &res),
        SString::from_str(env, "hello")
    );

    runtime.invoke_contract(addr, "clear_string", vec![]);

    let res = runtime.invoke_contract(addr, "read_string_plain", vec![]);
    assert_eq!(SString::from_val(env, &res), SString::from_str(env, ""));

    let dummy = SString::from_str(env, "LEAKED_FROM_ARG");
    let res = runtime.invoke_contract(addr, "read_string_with_arg", vec![dummy.into_val(env)]);
    assert_eq!(SString::from_val(env, &res), SString::from_str(env, ""));

    let restored = SString::from_str(env, "restored");
    runtime.invoke_contract(addr, "set_string", vec![restored.clone().into_val(env)]);
    let res = runtime.invoke_contract(addr, "read_string_plain", vec![]);
    assert_eq!(SString::from_val(env, &res), restored);
}

#[test]
fn deleted_bytes_and_fixed_bytes_return_zero_without_leaking_arg() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    runtime.invoke_contract(addr, "clear_bytes", vec![]);

    let res = runtime.invoke_contract(addr, "read_bytes_plain", vec![]);
    assert_eq!(Bytes::from_val(env, &res), Bytes::new(env));

    let dummy_b = Bytes::from_slice(env, &[0xAA, 0xBB, 0xCC]);
    let res = runtime.invoke_contract(addr, "read_bytes_with_arg", vec![dummy_b.into_val(env)]);
    assert_eq!(Bytes::from_val(env, &res), Bytes::new(env));

    let res = runtime.invoke_contract(addr, "read_b4_plain", vec![]);
    assert_eq!(
        BytesN::<4>::from_val(env, &res),
        BytesN::from_array(env, &[0u8; 4])
    );

    let dummy_b4 = BytesN::from_array(env, &[0xCA, 0xFE, 0x12, 0x34]);
    let res = runtime.invoke_contract(addr, "read_b4_with_arg", vec![dummy_b4.into_val(env)]);
    assert_eq!(
        BytesN::<4>::from_val(env, &res),
        BytesN::from_array(env, &[0u8; 4])
    );

    let res = runtime.invoke_contract(addr, "read_b32_plain", vec![]);
    assert_eq!(
        BytesN::<32>::from_val(env, &res),
        BytesN::from_array(env, &[0u8; 32])
    );

    let new_b = Bytes::from_slice(env, &[0x12, 0x34]);
    runtime.invoke_contract(addr, "set_bytes", vec![new_b.clone().into_val(env)]);
    let res = runtime.invoke_contract(addr, "read_bytes_plain", vec![]);
    assert_eq!(Bytes::from_val(env, &res), new_b);
}

#[test]
fn uninitialized_and_deleted_address_returns_void_without_leaking_arg() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    let alice = Address::generate(env);

    // Uninitialized address storage
    let uninit_plain = runtime.invoke_contract(addr, "read_addr_plain", vec![]);
    assert!(uninit_plain.is_void());
    let uninit_with_arg =
        runtime.invoke_contract(addr, "read_addr_with_arg", vec![alice.into_val(env)]);
    assert!(uninit_with_arg.is_void());
    assert!(!bool::from_val(
        env,
        &runtime.invoke_contract(addr, "equals_addr", vec![alice.into_val(env)])
    ));

    // Set address and verify read + equality
    runtime.invoke_contract(addr, "set_addr", vec![alice.into_val(env)]);
    let set_val = Address::from_val(
        env,
        &runtime.invoke_contract(addr, "read_addr_plain", vec![]),
    );
    assert_eq!(set_val, alice);
    assert!(bool::from_val(
        env,
        &runtime.invoke_contract(addr, "equals_addr", vec![alice.into_val(env)])
    ));

    // Delete address and verify it no longer traps or leaks caller arg
    runtime.invoke_contract(addr, "clear_addr", vec![]);
    let del_plain = runtime.invoke_contract(addr, "read_addr_plain", vec![]);
    assert!(del_plain.is_void());
    let del_with_arg =
        runtime.invoke_contract(addr, "read_addr_with_arg", vec![alice.into_val(env)]);
    assert!(del_with_arg.is_void());
    assert!(!bool::from_val(
        env,
        &runtime.invoke_contract(addr, "equals_addr", vec![alice.into_val(env)])
    ));
}

#[test]
fn deleted_user_type_and_dynamic_array_return_defaults() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    runtime.invoke_contract(addr, "push_arr", vec![10_u64.into_val(env)]);
    runtime.invoke_contract(addr, "push_arr", vec![20_u64.into_val(env)]);
    let res = runtime.invoke_contract(addr, "read_arr", vec![]);
    assert_eq!(
        SVec::<u64>::from_val(env, &res),
        soroban_sdk::vec![env, 10_u64, 20]
    );

    runtime.invoke_contract(addr, "clear_udvt_and_arr", vec![]);

    let res = runtime.invoke_contract(addr, "read_u", vec![]);
    assert_eq!(u64::from_val(env, &res), 0);
    let res = runtime.invoke_contract(addr, "read_mb4", vec![]);
    assert_eq!(
        BytesN::<4>::from_val(env, &res),
        BytesN::from_array(env, &[0u8; 4])
    );
    let res = runtime.invoke_contract(addr, "read_arr", vec![]);
    assert_eq!(SVec::<u64>::from_val(env, &res), SVec::new(env));
}
