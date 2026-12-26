// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::FromVal;

// `delete` removed the storage entry of a struct or fixed-length array. Reading a field or
// element after that failed, since there was no object to read it from.

#[test]
fn delete_struct_in_storage() {
    let runtime = build_solidity(
        r#"
contract C {
    struct Inner { uint64 x; uint64[] list; }
    struct S { uint64 a; bool b; string name; Inner inner; }
    S persistent p;
    S instance i;
    S temporary t;

    function set() public {
        uint64[] memory list = new uint64[](2);
        p = S(7, true, "abc", Inner(8, list));
        i = p;
        t = p;
    }

    function clear() public { delete p; delete i; delete t; }

    function sum() public view returns (uint64) {
        return p.a + i.a + t.a + p.inner.x + i.inner.x + t.inner.x
            + uint64(p.inner.list.length) + (p.b ? 100 : 0) + (i.b ? 100 : 0) + (t.b ? 100 : 0);
    }

    function name() public view returns (string memory) { return p.name; }

    function write_field() public returns (uint64) {
        p.a = 3;
        p.a += 1;
        p.inner.list.push(5);
        return p.a * 10 + p.inner.list[0];
    }

    function copy() public view returns (uint64) {
        S memory m = p;
        return m.a;
    }
}"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();
    let call_u64 = |f: &str| u64::from_val(env, &runtime.invoke_contract(addr, f, vec![]));

    runtime.invoke_contract(addr, "set", vec![]);
    assert_eq!(call_u64("sum"), 347);

    runtime.invoke_contract(addr, "clear", vec![]);
    assert_eq!(call_u64("sum"), 0);
    assert_eq!(call_u64("copy"), 0);
    let name = runtime.invoke_contract(addr, "name", vec![]);
    assert_eq!(
        soroban_sdk::String::from_val(env, &name),
        soroban_sdk::String::from_str(env, "")
    );
    assert_eq!(call_u64("write_field"), 45);

    // delete can be done again, and the struct can be used after that
    runtime.invoke_contract(addr, "clear", vec![]);
    assert_eq!(call_u64("sum"), 0);
    runtime.invoke_contract(addr, "set", vec![]);
    assert_eq!(call_u64("sum"), 347);
}

#[test]
fn delete_fixed_length_array_in_storage() {
    let runtime = build_solidity(
        r#"
contract C {
    uint64[3] a;

    function run() public returns (uint64) {
        a[0] = 1;
        a[2] = 5;
        delete a;
        uint64 cleared = a[0] + a[1] + a[2];
        a[1] = 4;
        return cleared * 100 + a[1] * 10 + a[2];
    }
}"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "run", vec![]);
    assert_eq!(u64::from_val(&runtime.env, &res), 40);
}
