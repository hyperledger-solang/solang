// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{Bytes, FromVal, IntoVal, Val};

#[test]
fn plain_storage_bytes_subscript_write() {
    // Regression test for #2157: writing a single byte of a plain
    // (non-struct, non-array) storage `bytes` variable trapped with
    // `bytes_put out of bounds`, as if writing into an empty object.
    let src = r#"
        contract c {
            bytes b;
            bytes persistent p;
            bytes instance i;
            bytes q;

            function f() public returns (bool) {
                b = hex"010203";
                b[1] = 0xff;
                return b[1] == 0xff;
            }
            function get_b() public view returns (bytes memory) { return b; }

            function write_first() public returns (bool) {
                b[0] = 0xaa;
                return b[0] == 0xaa;
            }

            function write_persistent() public returns (bool) {
                p = hex"010203";
                p[2] = 0xdd;
                return p[2] == 0xdd;
            }
            function get_p() public view returns (bytes memory) { return p; }

            function write_instance() public returns (bool) {
                i = hex"010203";
                i[0] = 0xee;
                return i[0] == 0xee;
            }
            function get_i() public view returns (bytes memory) { return i; }

            function write_after_push() public returns (bool) {
                q.push(0x01);
                q.push(0x02);
                q[1] = 0xbb;
                return q[1] == 0xbb;
            }
            function get_q() public view returns (bytes memory) { return q; }

            function write_after_memory_copy(bytes memory m) public returns (bool) {
                b = m;
                b[1] = 0xcc;
                return b[1] == 0xcc;
            }
        }
    "#;
    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    let t: Val = true.into_val(env);

    assert!(t.shallow_eq(&runtime.invoke_contract(addr, "f", vec![])));
    assert_eq!(
        Bytes::from_val(env, &runtime.invoke_contract(addr, "get_b", vec![])),
        Bytes::from_slice(env, &[0x01, 0xff, 0x03])
    );

    // The write must persist across invocations, not just within one call.
    assert!(t.shallow_eq(&runtime.invoke_contract(addr, "write_first", vec![])));
    assert_eq!(
        Bytes::from_val(env, &runtime.invoke_contract(addr, "get_b", vec![])),
        Bytes::from_slice(env, &[0xaa, 0xff, 0x03])
    );

    assert!(t.shallow_eq(&runtime.invoke_contract(addr, "write_persistent", vec![])));
    assert_eq!(
        Bytes::from_val(env, &runtime.invoke_contract(addr, "get_p", vec![])),
        Bytes::from_slice(env, &[0x01, 0x02, 0xdd])
    );

    assert!(t.shallow_eq(&runtime.invoke_contract(addr, "write_instance", vec![])));
    assert_eq!(
        Bytes::from_val(env, &runtime.invoke_contract(addr, "get_i", vec![])),
        Bytes::from_slice(env, &[0xee, 0x02, 0x03])
    );

    assert!(t.shallow_eq(&runtime.invoke_contract(addr, "write_after_push", vec![])));
    assert_eq!(
        Bytes::from_val(env, &runtime.invoke_contract(addr, "get_q", vec![])),
        Bytes::from_slice(env, &[0x01, 0xbb])
    );

    assert!(t.shallow_eq(&runtime.invoke_contract(
        addr,
        "write_after_memory_copy",
        vec![Bytes::from_array(env, &[0x10, 0x20, 0x30]).into_val(env)],
    )));
    assert_eq!(
        Bytes::from_val(env, &runtime.invoke_contract(addr, "get_b", vec![])),
        Bytes::from_slice(env, &[0x10, 0xcc, 0x30])
    );
}
