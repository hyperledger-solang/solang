// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{
    testutils::storage::{Instance, Persistent},
    FromVal, Val,
};

/// `uint64 id = next++;` has to increment `next`, even if `id` is never read. The unused variable
/// elimination used to drop the increment together with the variable.
#[test]
fn increment_with_unused_result() {
    let runtime = build_solidity(
        r#"
contract C {
    struct S {
        uint64 count;
    }

    uint64 persistent next = 5;
    uint64[] persistent arr;
    mapping(uint64 => uint64) persistent map;
    S persistent s;

    function post_increment() public returns (uint64) {
        uint64 id = next++;
        return next;
    }

    function pre_increment() public returns (uint64) {
        uint64 id = ++next;
        return next;
    }

    function post_decrement() public returns (uint64) {
        uint64 id = next--;
        return next;
    }

    function pre_decrement() public returns (uint64) {
        uint64 id = --next;
        return next;
    }

    function assigned() public returns (uint64) {
        uint64 id;
        id = next++;
        return next;
    }

    function in_expression() public returns (uint64) {
        uint64 id = (next++ * 2) + 1;
        return next;
    }

    function local() public pure returns (uint64) {
        uint64 x = 5;
        uint64 old = x++;
        return x;
    }

    function array_element() public returns (uint64) {
        arr.push(5);
        uint64 old = arr[0]++;
        return arr[0];
    }

    function mapping_element() public returns (uint64) {
        map[1] = 5;
        uint64 old = map[1]++;
        return map[1];
    }

    function struct_field() public returns (uint64) {
        s.count = 5;
        uint64 old = s.count++;
        return s.count;
    }

    // The operand must not be evaluated
    function not_evaluated() public returns (uint64) {
        bool a = next != next && next++ == 5;
        bool b = next == next || next-- == 5;
        uint64 c = next == next ? 0 : ++next;
        return next;
    }

    function evaluated_once() public returns (uint64) {
        uint64 x = 5;
        uint64 y = x == 5 ? x++ : x--;
        bool z = x == 6 && ++x == 7;
        return x;
    }

    // Neither of the variables is read
    function unused_operand() public returns (uint64) {
        uint64 a = 1;
        uint64 b = a++;
        a--;
        uint64 c = next++ + b;
        return next;
    }

    function in_loop() public returns (uint64) {
        for (uint64 i = 0; i < 3; i++) {
            uint64 old = next--;
        }
        return next;
    }

    function in_literals() public pure returns (uint64) {
        uint64 x = 3;
        uint64[2] memory a = [x++, x++];
        S memory b = S(x++);
        bytes memory c = abi.encode(x++, uint32(x++));
        return x;
    }

    function index_of_destructured_array() public pure returns (uint64) {
        uint64[] memory a = new uint64[](8);
        uint32 i = 4;
        uint64 x;
        (a[i++], x) = (1, 2);
        return i + x;
    }

    function index_in_nested_assignment() public pure returns (uint64) {
        uint64[] memory a = new uint64[](8);
        uint32 i = 4;
        uint64 x = (a[i++] = 2);
        return i + x;
    }

    function call_in_index() public returns (uint64) {
        uint64[] memory a = new uint64[](8);
        a[increment()] = 1;
        return next;
    }

    function increment() internal returns (uint32) {
        next += 1;
        return 0;
    }

    function index_of_unused_array() public pure returns (uint64) {
        uint64[] memory a = new uint64[](8);
        uint32 i = 4;
        a[i++] = 1;
        a[i++] = 2;
        return i;
    }
}
        "#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    // Some of the functions modify the same state variable
    for (name, expected) in [
        ("post_increment", 6u64),
        ("pre_increment", 7),
        ("post_decrement", 6),
        ("pre_decrement", 5),
        ("assigned", 6),
        ("in_expression", 7),
        ("local", 6),
        ("array_element", 6),
        ("mapping_element", 6),
        ("struct_field", 6),
        ("index_of_unused_array", 6),
        ("not_evaluated", 7),
        ("evaluated_once", 7),
        ("unused_operand", 8),
        ("in_loop", 5),
        ("call_in_index", 6),
        ("in_literals", 8),
        ("index_of_destructured_array", 7),
        ("index_in_nested_assignment", 7),
    ] {
        let res: Val = runtime.invoke_contract(addr, name, vec![]);
        assert_eq!(u64::from_val(env, &res), expected, "{name}");
    }
}

/// The TTL has to be extended, even if the return value of `extendTtl()` is not read.
#[test]
fn extend_ttl_with_unused_result() {
    let runtime = build_solidity(
        r#"
contract C {
    uint64 persistent count = 1;

    function extend() public {
        int64 a = count.extendTtl(5000, 6000);
        int64 b = extendInstanceTtl(6000, 7000);
    }
}
        "#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    runtime.invoke_contract(addr, "extend", vec![]);

    env.as_contract(addr, || {
        let persistent = env.storage().persistent();
        // `count` is the only persistent entry
        let key = persistent.all().keys().first().unwrap();
        assert_eq!(persistent.get_ttl(&key), 6000);
        assert_eq!(env.storage().instance().get_ttl(), 7000);
    });
}
