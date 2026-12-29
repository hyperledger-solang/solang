// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{Bytes, BytesN, FromVal, IntoVal, Val};

fn bytes_eq(env: &soroban_sdk::Env, result: &Val, expected: &[u8]) -> bool {
    Bytes::from_val(env, result) == Bytes::from_slice(env, expected)
}

#[test]
fn delete_storage_bytes_element_zeroes_selected_byte() {
    let src = r#"
        contract c {
            bytes persistent pdata;
            bytes instance idata;
            struct S { bytes buf; }
            S persistent s;
            mapping(uint64 => bytes) persistent m;

            function init() public {
                pdata.push(0x11);
                pdata.push(0x22);
                pdata.push(0x33);
                pdata.push(0x44);

                idata.push(0xaa);
                idata.push(0xbb);
                idata.push(0xcc);

                s.buf.push(0x55);
                s.buf.push(0x66);
                s.buf.push(0x77);

                m[1].push(0x01);
                m[1].push(0x02);
                m[1].push(0x03);
            }

            function del_p(uint32 i) public { delete pdata[i]; }
            function get_p() public view returns (bytes memory) { return pdata; }
            function get_p_at(uint32 i) public view returns (bytes1) { return pdata[i]; }

            function del_i(uint32 i) public { delete idata[i]; }
            function get_i() public view returns (bytes memory) { return idata; }

            function del_s(uint32 i) public { delete s.buf[i]; }
            function get_s() public view returns (bytes memory) { return s.buf; }

            function del_m(uint64 k, uint32 i) public { delete m[k][i]; }
            function get_m(uint64 k) public view returns (bytes memory) { return m[k]; }
        }
    "#;

    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    runtime.invoke_contract(addr, "init", vec![]);

    runtime.invoke_contract(addr, "del_p", vec![1_u32.into_val(env)]);
    runtime.invoke_contract(addr, "del_p", vec![3_u32.into_val(env)]);
    let got_p = runtime.invoke_contract(addr, "get_p", vec![]);
    assert!(bytes_eq(env, &got_p, &[0x11, 0x00, 0x33, 0x00]));
    let b1 = runtime.invoke_contract(addr, "get_p_at", vec![1_u32.into_val(env)]);
    assert_eq!(
        BytesN::<1>::from_val(env, &b1),
        BytesN::from_array(env, &[0x00])
    );
    let b2 = runtime.invoke_contract(addr, "get_p_at", vec![2_u32.into_val(env)]);
    assert_eq!(
        BytesN::<1>::from_val(env, &b2),
        BytesN::from_array(env, &[0x33])
    );

    runtime.invoke_contract(addr, "del_i", vec![1_u32.into_val(env)]);
    let got_i = runtime.invoke_contract(addr, "get_i", vec![]);
    assert!(bytes_eq(env, &got_i, &[0xaa, 0x00, 0xcc]));

    runtime.invoke_contract(addr, "del_s", vec![0_u32.into_val(env)]);
    let got_s = runtime.invoke_contract(addr, "get_s", vec![]);
    assert!(bytes_eq(env, &got_s, &[0x00, 0x66, 0x77]));

    runtime.invoke_contract(
        addr,
        "del_m",
        vec![1_u64.into_val(env), 2_u32.into_val(env)],
    );
    let got_m = runtime.invoke_contract(addr, "get_m", vec![1_u64.into_val(env)]);
    assert!(bytes_eq(env, &got_m, &[0x01, 0x02, 0x00]));
}
