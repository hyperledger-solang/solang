// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, Val};

/// A state variable which is loaded, and then modified on only one of two paths, has to be loaded
/// again after the paths join. The dead storage pass used to reuse the old value.
#[test]
fn load_after_conditional_store() {
    let runtime = build_solidity(
        r#"
contract C {
    struct S {
        uint64 a;
        uint64 b;
    }

    uint64 persistent n;
    uint64 persistent m = 3;
    S persistent s;
    uint64[] persistent elements;
    uint64[] persistent list;
    mapping(uint64 => uint64) persistent map;

    function add() internal {
        n += 1;
    }

    function key() internal pure returns (uint64) {
        return 1;
    }

    function in_if(bool) public returns (uint64) {
        n = 5;
        if (n == 5) {
            n = 6;
        }
        return n;
    }

    function in_else(bool) public returns (uint64) {
        n = 5;
        if (n != 5) {
            m = 1;
        } else {
            n = 6;
        }
        return n;
    }

    function nested(bool c) public returns (uint64) {
        n = 5;
        if (n == 5) {
            if (c) {
                n = 6;
            }
        }
        return n;
    }

    function read_before(bool c) public returns (uint64) {
        n = 5;
        uint64 x = n;
        if (c) {
            n = 6;
        }
        return n * 10 + x;
    }

    function read_in_condition(bool) public returns (uint64) {
        n = 5;
        if (n == 5 && n++ == 5) {
            return n;
        }
        return 0;
    }

    function ternary(bool) public returns (uint64) {
        n = 5;
        uint64 x = n == 5 ? ++n : 0;
        return n * 10 + x;
    }

    function logical_or(bool) public returns (uint64) {
        n = 5;
        bool x = n != 5 || ++n == 7;
        return x ? 0 : n;
    }

    function in_loop(bool) public returns (uint64) {
        n = 5;
        uint64 x = n;
        for (uint64 i = 0; i < 4; i++) {
            if (i == x - 3) {
                n = i;
            }
        }
        return n;
    }

    function loop_reads(bool) public returns (uint64) {
        n = 5;
        uint64 sum = 0;
        for (uint64 i = 0; i < 4; i++) {
            sum = sum * 10 + n;
            if (i % 2 == 1) {
                n++;
            }
        }
        return sum;
    }

    function break_out(bool) public returns (uint64) {
        n = 5;
        uint64 x = n;
        while (true) {
            if (x == 5) {
                n = 6;
                break;
            }
            x++;
        }
        return n;
    }

    function call(bool c) public returns (uint64) {
        n = 5;
        uint64 x = n;
        if (c) {
            add();
        }
        return n * 10 + x;
    }

    function other_variable(bool) public returns (uint64) {
        n = 5;
        uint64 x = m;
        if (n == 5) {
            n = 6;
        }
        return m * 10 + x;
    }

    function mapping_element(bool) public returns (uint64) {
        n = 5;
        map[1] = 5;
        uint64 x = map[1];
        if (x == 5) {
            map[1] = 6;
        }
        return map[1] * 10 + x;
    }

    function mapping_other_key(bool) public returns (uint64) {
        n = 5;
        map[1] = 5;
        map[2] = 7;
        uint64 x = map[1];
        if (x == 5) {
            map[2] = 8;
        }
        return map[1] * 10 + map[2];
    }

    function mapping_unknown_key(bool) public returns (uint64) {
        n = 5;
        map[1] = 5;
        uint64 x = map[1];
        if (x == 5) {
            map[key()] = 6;
        }
        return map[1] * 10 + x;
    }

    function struct_field(bool) public returns (uint64) {
        n = 5;
        s.a = 5;
        uint64 x = s.a;
        if (x == 5) {
            s.a = 6;
        }
        return s.a * 10 + x;
    }

    function whole_struct(bool) public returns (uint64) {
        n = 5;
        s = S(5, 1);
        uint64 x = s.a;
        if (x == 5) {
            s = S(6, 2);
        }
        return s.a * 10 + s.b;
    }

    function array_element(bool) public returns (uint64) {
        n = 5;
        elements.push(5);
        uint64 x = elements[0];
        if (x == 5) {
            elements[0] = 6;
        }
        return elements[0] * 10 + x;
    }

    function array_length(bool) public returns (uint64) {
        n = 5;
        list.push(5);
        uint64 x = uint64(list.length);
        if (x == 1) {
            list.push(6);
        }
        return uint64(list.length) * 10 + x;
    }

    function deleted(bool) public returns (uint64) {
        n = 5;
        uint64 x = n;
        if (x == 5) {
            delete n;
        }
        return n * 10 + x;
    }

    function two_ifs(bool) public returns (uint64) {
        n = 5;
        if (n == 5) {
            n = 6;
        }
        if (n == 6) {
            n = 7;
        }
        return n;
    }

    function both_branches(bool) public returns (uint64) {
        n = 5;
        if (n == 5) {
            n = 6;
        } else {
            n = 7;
        }
        return n;
    }
}
        "#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    // The expected values are what the EVM returns
    for (name, expected) in [
        ("in_if", 6u64),
        ("in_else", 6),
        ("nested", 6),
        ("read_before", 65),
        ("read_in_condition", 6),
        ("ternary", 66),
        ("logical_or", 6),
        ("in_loop", 2),
        ("loop_reads", 5566),
        ("break_out", 6),
        ("call", 65),
        ("other_variable", 33),
        ("mapping_element", 65),
        ("mapping_other_key", 58),
        ("mapping_unknown_key", 65),
        ("struct_field", 65),
        ("whole_struct", 62),
        ("array_element", 65),
        ("array_length", 21),
        ("deleted", 5),
        ("two_ifs", 7),
        ("both_branches", 6),
    ] {
        let res: Val = runtime.invoke_contract(addr, name, vec![true.into_val(env)]);
        assert_eq!(u64::from_val(env, &res), expected, "{name}");
    }
}
