// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{Bytes, BytesN, FromVal, IntoVal, Vec as SVec};

const CONTRACT: &str = r#"
    contract MappingsPushPop {
        struct Bucket {
            uint64[] items;
            bytes data;
        }

        mapping(uint32 => uint64[]) persistent arr_map;
        mapping(uint32 => uint64[]) instance inst_arr_map;
        mapping(uint32 => mapping(uint32 => uint64[])) persistent nested_map;
        mapping(uint32 => bytes) persistent bytes_map;
        mapping(uint32 => Bucket) persistent bucket_map;

        function push_arr(uint32 k, uint64 v) public { arr_map[k].push(v); }
        function push_arr_default(uint32 k) public { arr_map[k].push(); }
        function pop_arr(uint32 k) public { arr_map[k].pop(); }
        function get_arr_elem(uint32 k, uint32 i) public view returns (uint64) {
            return arr_map[k][i];
        }
        function get_arr(uint32 k) public view returns (uint64[] memory) {
            return arr_map[k];
        }

        function push_inst(uint32 k, uint64 v) public { inst_arr_map[k].push(v); }
        function get_inst(uint32 k) public view returns (uint64[] memory) {
            return inst_arr_map[k];
        }

        function push_nested(uint32 a, uint32 b, uint64 v) public {
            nested_map[a][b].push(v);
        }
        function pop_nested(uint32 a, uint32 b) public {
            nested_map[a][b].pop();
        }
        function get_nested(uint32 a, uint32 b) public view returns (uint64[] memory) {
            return nested_map[a][b];
        }

        function push_bytes(uint32 k, bytes1 b) public { bytes_map[k].push(b); }
        function pop_bytes(uint32 k) public { bytes_map[k].pop(); }
        function set_byte(uint32 k, uint32 i, bytes1 b) public { bytes_map[k][i] = b; }
        function get_byte(uint32 k, uint32 i) public view returns (bytes1) {
            return bytes_map[k][i];
        }
        function get_bytes(uint32 k) public view returns (bytes memory) {
            return bytes_map[k];
        }

        function push_bucket_item(uint32 k, uint64 v) public { bucket_map[k].items.push(v); }
        function pop_bucket_item(uint32 k) public { bucket_map[k].items.pop(); }
        function get_bucket_items(uint32 k) public view returns (uint64[] memory) {
            return bucket_map[k].items;
        }
        function push_bucket_byte(uint32 k, bytes1 b) public { bucket_map[k].data.push(b); }
        function set_bucket_byte(uint32 k, uint32 i, bytes1 b) public {
            bucket_map[k].data[i] = b;
        }
        function get_bucket_byte(uint32 k, uint32 i) public view returns (bytes1) {
            return bucket_map[k].data[i];
        }
        function get_bucket_data(uint32 k) public view returns (bytes memory) {
            return bucket_map[k].data;
        }
    }
"#;

#[test]
fn mapping_dynamic_array_push_and_pop() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let get_arr = |fn_name: &str, k: u32| -> SVec<u64> {
        let res = runtime.invoke_contract(addr, fn_name, vec![k.into_val(env)]);
        SVec::<u64>::from_val(env, &res)
    };
    let push = |fn_name: &str, k: u32, v: u64| {
        let args = vec![k.into_val(env), v.into_val(env)];
        runtime.invoke_contract(addr, fn_name, args);
    };

    // Push to absent keys and existing keys
    push("push_arr", 1, 42);
    push("push_arr", 1, 99);
    runtime.invoke_contract(addr, "push_arr_default", vec![1_u32.into_val(env)]);
    push("push_arr", 2, 7);

    let elem_args = vec![1_u32.into_val(env), 0_u32.into_val(env)];
    let elem0 = u64::from_val(
        env,
        &runtime.invoke_contract(addr, "get_arr_elem", elem_args),
    );
    assert_eq!(elem0, 42);
    assert_eq!(get_arr("get_arr", 1), soroban_sdk::vec![env, 42_u64, 99, 0]);
    assert_eq!(get_arr("get_arr", 2), soroban_sdk::vec![env, 7_u64]);

    // Pop from mapping array
    runtime.invoke_contract(addr, "pop_arr", vec![1_u32.into_val(env)]);
    assert_eq!(get_arr("get_arr", 1), soroban_sdk::vec![env, 42_u64, 99]);

    // Instance storage mapping array
    push("push_inst", 5, 123);
    assert_eq!(get_arr("get_inst", 5), soroban_sdk::vec![env, 123_u64]);

    // Nested mapping array
    let n1 = vec![
        10_u32.into_val(env),
        20_u32.into_val(env),
        55_u64.into_val(env),
    ];
    let n2 = vec![
        10_u32.into_val(env),
        20_u32.into_val(env),
        66_u64.into_val(env),
    ];
    runtime.invoke_contract(addr, "push_nested", n1);
    runtime.invoke_contract(addr, "push_nested", n2);
    let q = vec![10_u32.into_val(env), 20_u32.into_val(env)];
    let got = SVec::<u64>::from_val(env, &runtime.invoke_contract(addr, "get_nested", q.clone()));
    assert_eq!(got, soroban_sdk::vec![env, 55_u64, 66]);

    runtime.invoke_contract(addr, "pop_nested", q.clone());
    let got = SVec::<u64>::from_val(env, &runtime.invoke_contract(addr, "get_nested", q));
    assert_eq!(got, soroban_sdk::vec![env, 55_u64]);
}

#[test]
fn mapping_bytes_and_struct_field_push_pop_subscript() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let b1 = |b: u8| BytesN::from_array(env, &[b]);
    let expect = |s: &[u8]| Bytes::from_slice(env, s);
    let push_b = |fn_name: &str, k: u32, b: u8| {
        let args = vec![k.into_val(env), b1(b).into_val(env)];
        runtime.invoke_contract(addr, fn_name, args);
    };

    // Direct mapping(uint32 => bytes)
    push_b("push_bytes", 1, 0xaa);
    push_b("push_bytes", 1, 0xbb);
    push_b("push_bytes", 1, 0xcc);

    let g0_args = vec![1_u32.into_val(env), 0_u32.into_val(env)];
    let r0 = runtime.invoke_contract(addr, "get_byte", g0_args);
    assert_eq!(BytesN::<1>::from_val(env, &r0), b1(0xaa));

    let set_args = vec![
        1_u32.into_val(env),
        1_u32.into_val(env),
        b1(0x99).into_val(env),
    ];
    runtime.invoke_contract(addr, "set_byte", set_args);
    runtime.invoke_contract(addr, "pop_bytes", vec![1_u32.into_val(env)]);

    let all = runtime.invoke_contract(addr, "get_bytes", vec![1_u32.into_val(env)]);
    assert_eq!(Bytes::from_val(env, &all), expect(&[0xaa, 0x99]));

    // Struct inside mapping: both dynamic array and bytes fields
    let pi = |v: u64| vec![3_u32.into_val(env), v.into_val(env)];
    runtime.invoke_contract(addr, "push_bucket_item", pi(100));
    runtime.invoke_contract(addr, "push_bucket_item", pi(200));
    runtime.invoke_contract(addr, "pop_bucket_item", vec![3_u32.into_val(env)]);
    let items = runtime.invoke_contract(addr, "get_bucket_items", vec![3_u32.into_val(env)]);
    assert_eq!(
        SVec::<u64>::from_val(env, &items),
        soroban_sdk::vec![env, 100_u64]
    );

    push_b("push_bucket_byte", 3, 0x11);
    push_b("push_bucket_byte", 3, 0x22);
    let sb = vec![
        3_u32.into_val(env),
        0_u32.into_val(env),
        b1(0xff).into_val(env),
    ];
    runtime.invoke_contract(addr, "set_bucket_byte", sb);

    let gb = runtime.invoke_contract(
        addr,
        "get_bucket_byte",
        vec![3_u32.into_val(env), 0_u32.into_val(env)],
    );
    assert_eq!(BytesN::<1>::from_val(env, &gb), b1(0xff));
    let data = runtime.invoke_contract(addr, "get_bucket_data", vec![3_u32.into_val(env)]);
    assert_eq!(Bytes::from_val(env, &data), expect(&[0xff, 0x22]));
}
