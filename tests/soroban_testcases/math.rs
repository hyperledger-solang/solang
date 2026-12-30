// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal, Val};

#[test]
fn math() {
    let runtime = build_solidity(
        r#"contract math {
        function max(uint64 a, uint64 b) public returns (uint64) {
            if (a > b) {
                return a;
            } else {
                return b;
            }
        }
    }"#,
        |_| {},
    );

    let arg: Val = 5_u64.into_val(&runtime.env);
    let arg2: Val = 4_u64.into_val(&runtime.env);

    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, "max", vec![arg, arg2]);

    let expected: Val = 5_u64.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));
}

#[test]
fn assignments_before_return_ternary() {
    let runtime = build_solidity(
        r#"contract math {
        function nested_if(uint64 n) public returns (uint64) {
            uint64 x = 0;
            if (n > 1) {
                x = 5;
                if (n > 2) return n > 9 ? 1 : 2;
            }
            return x;
        }
        function in_loop(uint64 n) public returns (uint64) {
            uint64 sum = 0;
            for (uint64 i = 0; i < n; i++) {
                sum += 10;
                if (sum > 30) return n > 9 ? 1 : 2;
            }
            return sum;
        }
        function in_while(uint64 n) public returns (uint64) {
            uint64 sum = 0;
            uint64 i = 0;
            while (i < 5) {
                i++;
                sum += n;
                if (sum > 30) return n > 9 ? 1 : 2;
            }
            return sum;
        }
        function pair(uint64 n) internal returns (uint64, uint64) {
            uint64 x = 0;
            if (n > 1) {
                x = 5;
                if (n > 2) return n > 9 ? (uint64(1), uint64(2)) : (uint64(3), uint64(4));
            }
            return (x, x + 1);
        }
        function tuple(uint64 n) public returns (uint64) {
            (uint64 a, uint64 b) = pair(n);
            return a * 10 + b;
        }
        function chained(uint64 n) public returns (uint64) {
            uint64 x = 0;
            if (n > 1) {
                x = 5;
                if (n > 2) return n > 9 ? 1 : n > 5 ? 2 : 3;
            }
            return x;
        }
    }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();

    for (name, n, expected) in [
        ("nested_if", 1_u64, 0_u64),
        ("nested_if", 2, 5),
        ("nested_if", 3, 2),
        ("nested_if", 10, 1),
        ("in_loop", 0, 0),
        ("in_loop", 3, 30),
        ("in_loop", 4, 2),
        ("in_loop", 10, 1),
        ("in_while", 3, 15),
        ("in_while", 7, 2),
        ("in_while", 20, 1),
        ("tuple", 1, 1),
        ("tuple", 2, 56),
        ("tuple", 3, 34),
        ("tuple", 10, 12),
        ("chained", 1, 0),
        ("chained", 2, 5),
        ("chained", 3, 3),
        ("chained", 6, 2),
        ("chained", 10, 1),
    ] {
        let res = runtime.invoke_contract(addr, name, vec![n.into_val(&runtime.env)]);
        assert_eq!(u64::from_val(&runtime.env, &res), expected, "{name}({n})");
    }
}

#[test]
fn math_same_name() {
    let src = build_solidity(
        r#"contract math {
        function max(uint64 a, uint64 b) public returns (uint64) {
            if (a > b) {
                return a;
            } else {
                return b;
            }
        }
    
        function max(uint64 a, uint64 b, uint64 c) public returns (uint64) {
            if (a > b) {
                if (a > c) {
                    return a;
                } else {
                    return c;
                }
            } else {
                if (b > c) {
                    return b;
                } else {
                    return c;
                }
            }
        }
    }
    "#,
        |_| {},
    );

    let addr = src.contracts.last().unwrap();

    let arg1: Val = 5_u64.into_val(&src.env);
    let arg2: Val = 4_u64.into_val(&src.env);
    let res = src.invoke_contract(addr, "max_uint64_uint64", vec![arg1, arg2]);
    let expected: Val = 5_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));

    let arg1: Val = 5_u64.into_val(&src.env);
    let arg2: Val = 4_u64.into_val(&src.env);
    let arg3: Val = 6_u64.into_val(&src.env);
    let res = src.invoke_contract(addr, "max_uint64_uint64_uint64", vec![arg1, arg2, arg3]);
    let expected: Val = 6_u64.into_val(&src.env);
    assert!(expected.shallow_eq(&res));
}

#[test]
fn i128_ops() {
    let runtime = build_solidity(
        r#"contract math {
        function add(int128 a, int128 b) public returns (int128) {
            return a + b;
        }

        function sub(int128 a, int128 b) public returns (int128) {
            return a - b;
        }

        function mul(int128 a, int128 b) public returns (int128) {
            return a * b;
        }

        function div(int128 a, int128 b) public returns (int128) {
            return a / b;
        }

        function mod(int128 a, int128 b) public returns (int128) {
            return a % b;
        }
    }"#,
        |_| {},
    );

    let arg: Val = 5_i128.into_val(&runtime.env);
    let arg2: Val = 4_i128.into_val(&runtime.env);

    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, "add", vec![arg, arg2]);

    let expected: Val = 9_i128.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "sub", vec![arg, arg2]);

    let expected: Val = 1_i128.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "mul", vec![arg, arg2]);

    let expected: Val = 20_i128.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "div", vec![arg, arg2]);

    let expected: Val = 1_i128.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "mod", vec![arg, arg2]);

    let expected: Val = 1_i128.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));
}

#[test]
fn u128_ops() {
    let runtime = build_solidity(
        r#"contract math {
        function add(uint128 a, uint128 b) public returns (uint128) {
            return a + b;
        }

        function sub(uint128 a, uint128 b) public returns (uint128) {
            return a - b;
        }

        function mul(uint128 a, uint128 b) public returns (uint128) {
            return a * b;
        }

        function div(uint128 a, uint128 b) public returns (uint128) {
            return a / b;
        }

        function mod(uint128 a, uint128 b) public returns (uint128) {
            return a % b;
        }
    }"#,
        |_| {},
    );

    let arg: Val = 5_u128.into_val(&runtime.env);
    let arg2: Val = 4_u128.into_val(&runtime.env);

    let addr = runtime.contracts.last().unwrap();
    let res = runtime.invoke_contract(addr, "add", vec![arg, arg2]);

    let expected: Val = 9_u128.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "sub", vec![arg, arg2]);

    let expected: Val = 1_u128.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "mul", vec![arg, arg2]);

    let expected: Val = 20_u128.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "div", vec![arg, arg2]);

    let expected: Val = 1_u128.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "mod", vec![arg, arg2]);

    let expected: Val = 1_u128.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));
}

#[test]
fn bool_roundtrip() {
    let runtime = build_solidity(
        r#"
        contract test {
            function flip(bool x) public returns (bool) {
                return !x;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let arg_true: Val = true.into_val(&runtime.env);
    let res = runtime.invoke_contract(addr, "flip", vec![arg_true]);
    let expected: Val = false.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));
}

#[test]
fn break_and_continue_after_nested_do_while() {
    // `j++` in the condition makes a wrong jump return a wrong value instead of looping forever
    let runtime = build_solidity(
        r#"contract math {
        function stop() public returns (uint64) {
            uint64 n = 0;
            for (uint64 i = 0; i < 5; i++) {
                uint64 j = 0;
                do { j++; } while (j < 2);
                if (i == 2 && j++ == 2) break;
                n += 1;
            }
            return n;
        }
        function skip() public returns (uint64) {
            uint64 n = 0;
            for (uint64 i = 0; i < 5; i++) {
                uint64 j = 0;
                do { j++; } while (j < 2);
                if (i == 2 && j++ == 2) continue;
                n += 1;
            }
            return n;
        }
    }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();

    for (name, expected) in [("stop", 2_u64), ("skip", 4)] {
        let res = runtime.invoke_contract(addr, name, vec![]);
        assert_eq!(u64::from_val(&runtime.env, &res), expected, "{name}");
    }
}

#[test]
fn u32_roundtrip() {
    let runtime = build_solidity(
        r#"
        contract test {
            function id(uint32 x) public returns (uint32) {
                return x;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let arg: Val = (42_u32).into_val(&runtime.env);
    let res = runtime.invoke_contract(addr, "id", vec![arg]);
    let expected: Val = (42_u32).into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));
}

#[test]
fn u32_ops() {
    let runtime = build_solidity(
        r#"contract math {
        function add(uint32 a, uint32 b) public returns (uint32) {
            return a + b;
        }

        function sub(uint32 a, uint32 b) public returns (uint32) {
            return a - b;
        }

        function mul(uint32 a, uint32 b) public returns (uint32) {
            return a * b;
        }

        function div(uint32 a, uint32 b) public returns (uint32) {
            return a / b;
        }

        function mod(uint32 a, uint32 b) public returns (uint32) {
            return a % b;
        }
    }"#,
        |_| {},
    );

    let arg: Val = 5_u32.into_val(&runtime.env);
    let arg2: Val = 4_u32.into_val(&runtime.env);

    let addr = runtime.contracts.last().unwrap();

    let res = runtime.invoke_contract(addr, "add", vec![arg, arg2]);
    let expected: Val = 9_u32.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "sub", vec![arg, arg2]);
    let expected: Val = 1_u32.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "mul", vec![arg, arg2]);
    let expected: Val = 20_u32.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "div", vec![arg, arg2]);
    let expected: Val = 1_u32.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "mod", vec![arg, arg2]);
    let expected: Val = 1_u32.into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));
}

#[test]
fn i32_roundtrip() {
    let runtime = build_solidity(
        r#"
        contract test {
            function id(int32 x) public returns (int32) {
                return x;
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let arg: Val = (42_i32).into_val(&runtime.env);
    let res = runtime.invoke_contract(addr, "id", vec![arg]);
    let expected: Val = (42_i32).into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));
}

#[test]
fn i32_ops() {
    let runtime = build_solidity(
        r#"contract math {
        function add(int32 a, int32 b) public returns (int32) {
            return a + b;
        }

        function sub(int32 a, int32 b) public returns (int32) {
            return a - b;
        }

        function mul(int32 a, int32 b) public returns (int32) {
            return a * b;
        }

        function div(int32 a, int32 b) public returns (int32) {
            return a / b;
        }

        function mod(int32 a, int32 b) public returns (int32) {
            return a % b;
        }
    }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let arg: Val = (5_i32).into_val(&runtime.env);
    let arg2: Val = (4_i32).into_val(&runtime.env);

    let res = runtime.invoke_contract(addr, "add", vec![arg, arg2]);
    let expected: Val = (9_i32).into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "sub", vec![arg, arg2]);
    let expected: Val = (1_i32).into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "mul", vec![arg, arg2]);
    let expected: Val = (20_i32).into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "div", vec![arg, arg2]);
    let expected: Val = (1_i32).into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "mod", vec![arg, arg2]);
    let expected: Val = (1_i32).into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));
}

#[test]
fn i64_roundtrip() {
    let runtime = build_solidity(
        r#"
        contract test {
            function id(int64 x) public returns (int64) {
                return x;
            }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let arg: Val = (-42_i64).into_val(&runtime.env);
    let res = runtime.invoke_contract(addr, "id", vec![arg]);
    let expected: Val = (-42_i64).into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));
}

#[test]
fn i64_ops() {
    let runtime = build_solidity(
        r#"contract math {
        function add(int64 a, int64 b) public returns (int64) { return a + b; }
        function sub(int64 a, int64 b) public returns (int64) { return a - b; }
        function mul(int64 a, int64 b) public returns (int64) { return a * b; }
        function div(int64 a, int64 b) public returns (int64) { return a / b; }
        function mod(int64 a, int64 b) public returns (int64) { return a % b; }
    }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let a: Val = (5_i64).into_val(&runtime.env);
    let b: Val = (-4_i64).into_val(&runtime.env);

    let res = runtime.invoke_contract(addr, "add", vec![a, b]);
    let expected: Val = (1_i64).into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "sub", vec![a, b]);
    let expected: Val = (9_i64).into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "mul", vec![a, b]);
    let expected: Val = (-20_i64).into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "div", vec![a, b]);
    let expected: Val = (-1_i64).into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));

    let res = runtime.invoke_contract(addr, "mod", vec![a, b]);
    let expected: Val = (1_i64).into_val(&runtime.env);
    assert!(expected.shallow_eq(&res));
}

#[test]
fn commutative_op_on_same_operand() {
    let runtime = build_solidity(
        r#"contract math {
        function area(uint64 side) public returns (uint64) {
            uint64 a = side * side;
            return a;
        }
        function doubled(uint64 x) public returns (uint64) {
            x = x + x;
            return x;
        }
        function area_twice(uint64 side) public returns (uint64) {
            uint64 a = side * side;
            uint64 b = side * side;
            return a + b;
        }
        function square_i128(int128 x) public returns (int128) {
            int128 y = x * x;
            return y;
        }
    }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let five: Val = 5_u64.into_val(&runtime.env);

    for (name, expected) in [("area", 25_u64), ("doubled", 10), ("area_twice", 50)] {
        let res = runtime.invoke_contract(addr, name, vec![five]);
        assert_eq!(u64::from_val(&runtime.env, &res), expected, "{name}");
    }

    let arg: Val = (-12_i128).into_val(&runtime.env);
    let res = runtime.invoke_contract(addr, "square_i128", vec![arg]);
    assert_eq!(i128::from_val(&runtime.env, &res), 144);
}
