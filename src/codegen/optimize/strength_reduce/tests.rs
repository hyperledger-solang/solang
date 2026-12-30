// SPDX-License-Identifier: Apache-2.0

#![cfg(test)]
use super::expression_values::expression_values;
use super::{highest_set_bit, Variables};
use crate::codegen::optimize::strength_reduce::value::Value;
use crate::codegen::Expression;
use crate::sema::ast::{Namespace, Type};
use bitvec::prelude::BitArray;
use num_bigint::BigInt;
use std::collections::{HashMap, HashSet};

#[test]
fn test_highest_bit() {
    assert_eq!(highest_set_bit(&[0, 0, 0]), 0);
    assert_eq!(highest_set_bit(&[0, 1, 0]), 8);
    assert_eq!(highest_set_bit(&[0, 0x80, 0]), 15);
    assert_eq!(highest_set_bit(&[0, 0, 0, 1, 0]), 24);
    assert_eq!(highest_set_bit(&[0x80, 0xff, 0xff]), 23);
    assert_eq!(
        highest_set_bit(
            &hex::decode("fcff030000000000000000000000000000000000000000000000000000000000")
                .unwrap()
        ),
        17
    );
}

#[test]
fn signed_bounds() {
    // the bits which are known, their values, and the bounds of an 8 bit value
    for (known_bits, value, min, max) in [
        (0b0000_0000, 0b0000_0000, -128, 127),
        (0b1000_0000, 0b0000_0000, 0, 127),
        (0b1000_0000, 0b1000_0000, -128, -1),
        (0b1111_0000, 0b1110_0000, -32, -17),
        (0b0000_0001, 0b0000_0001, -127, 127),
        (0b1111_1111, 0b1111_1011, -5, -5),
        (0b1111_1111, 0b0000_0101, 5, 5),
    ] {
        // the bits above the type can be known or unknown
        for above in [0u8, 0xff] {
            let mut known = [above; 32];
            known[0] = known_bits;
            let mut bits = [0u8; 32];
            bits[0] = value;

            let v = Value {
                known_bits: BitArray::new(known),
                value: BitArray::new(bits),
                bits: 8,
            };

            let bound = |b: BitArray<[u8; 32]>| BigInt::from_signed_bytes_le(&b.into_inner());

            assert_eq!(bound(v.get_signed_min_value()), BigInt::from(min));
            assert_eq!(bound(v.get_signed_max_value()), BigInt::from(max));
        }
    }
}

#[test]
fn expression_known_bits() {
    use crate::Target;
    use solang_parser::pt::Loc;

    let ns = Namespace::new(Target::default_polkadot());
    let loc = Loc::Codegen;

    let mut vars: Variables = HashMap::new();

    // zero extend 1
    let expr = Expression::ZeroExt {
        loc,
        ty: Type::Uint(128),
        expr: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Uint(64),
            value: BigInt::from(16),
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);

    let v = res.iter().next().unwrap();

    assert!(v.all_known());
    assert!(v.value[4]);

    // zero extend unknown value
    let expr = Expression::ZeroExt {
        loc,
        ty: Type::Uint(128),
        expr: Box::new(Expression::FunctionArg {
            loc,
            ty: Type::Uint(64),
            arg_no: 0,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);

    let v = res.iter().next().unwrap();

    assert!(!v.all_known());
    assert!(!v.known_bits[0..63].all());
    assert!(v.known_bits[64..128].all());
    assert!(!v.value.all());

    // sign extend unknown value
    let expr = Expression::SignExt {
        loc,
        ty: Type::Int(128),
        expr: Box::new(Expression::FunctionArg {
            loc,
            ty: Type::Int(64),
            arg_no: 0,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);

    let v = res.iter().next().unwrap();

    assert!(!v.known_bits.all());
    assert!(!v.value.all());

    // get the sign.

    let expr = Expression::NumberLiteral {
        loc,
        ty: Type::Int(64),
        value: BigInt::from(0x8000_0000_0000_0000u64),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert_eq!(v.sign(), (true, true));

    // test: bitwise or
    // sign extend unknown value with known sign
    let expr = Expression::SignExt {
        loc,
        ty: Type::Int(128),
        expr: Box::new(Expression::BitwiseOr {
            loc,
            ty: Type::Int(64),
            left: Box::new(Expression::FunctionArg {
                loc,
                ty: Type::Int(64),
                arg_no: 0,
            }),
            right: Box::new(Expression::NumberLiteral {
                loc,
                ty: Type::Int(64),
                value: BigInt::from(0x8000_0000_0000_0000u64),
            }),
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(!v.known_bits[0..62].all());
    assert!(v.known_bits[63..128].all());
    assert!(!v.value[0..62].all());
    assert!(v.value[63..128].all());

    // test: trunc
    let expr = Expression::Trunc {
        loc,
        ty: Type::Int(32),
        expr: Box::new(Expression::FunctionArg {
            loc,
            ty: Type::Int(64),
            arg_no: 0,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(!v.known_bits[0..32].all());
    assert!(v.known_bits[32..256].all());
    assert!(!v.value.all());

    // test: bitwise and
    // lets put unknown in a variable amd
    let res = expression_values(
        &Expression::FunctionArg {
            loc,
            ty: Type::Int(32),
            arg_no: 0,
        },
        &vars,
        &ns,
    );

    vars.insert(0, res);

    let expr = Expression::BitwiseAnd {
        loc,
        ty: Type::Int(32),
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Int(32),
            var_no: 0,
        }),
        right: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(0xffff),
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(!v.known_bits[0..16].all());
    assert!(v.known_bits[16..256].all());
    assert!(!v.value.all());

    // test: bitwise xor
    let vars = HashMap::new();

    let expr = Expression::BitwiseXor {
        loc,
        ty: Type::Int(32),
        left: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(-0x10000),
        }),
        right: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(0xff0000),
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(v.known_bits.all());
    assert!(!v.value[0..24].all());
    assert!(v.value[24..32].all());

    // test: add
    // first try some constants
    let expr = Expression::Add {
        loc,
        ty: Type::Int(32),
        overflowing: false,
        left: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(123456),
        }),
        right: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(7899900),
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(v.known_bits.all());

    let mut bs = (123456u32 + 7899900u32).to_le_bytes().to_vec();
    bs.resize(32, 0);

    assert_eq!(v.value.into_inner(), &bs[..]);

    // add: unknown plus constant
    let expr = Expression::Add {
        loc,
        ty: Type::Int(32),
        overflowing: false,
        left: Box::new(Expression::FunctionArg {
            loc,
            ty: Type::Int(32),
            arg_no: 0,
        }),
        right: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(7899900),
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(!v.known_bits.all());

    // add: unknown plus constant
    let expr = Expression::Add {
        loc,
        ty: Type::Uint(32),
        overflowing: false,
        left: Box::new(Expression::ZeroExt {
            loc,
            ty: Type::Uint(32),
            expr: Box::new(Expression::FunctionArg {
                loc,
                ty: Type::Uint(16),
                arg_no: 0,
            }),
        }),
        right: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Uint(32),
            value: BigInt::from(7899900),
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(!v.known_bits[0..17].all());
    assert!(v.known_bits[17..32].all());
    let mut value = BigInt::from_signed_bytes_le(&v.value.into_inner());

    // mask off the unknown bits and compare
    value &= BigInt::from(!0x1ffff);

    assert_eq!(value, BigInt::from(7899900 & !0x1ffff));

    // test: polkadot
    // first try some constants
    let expr = Expression::Subtract {
        loc,
        ty: Type::Int(32),
        overflowing: false,
        left: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(123456),
        }),
        right: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(-7899900),
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(v.known_bits.all());

    let mut bs = (123456i32 - -7899900i32).to_le_bytes().to_vec();
    bs.resize(32, 0);

    assert_eq!(v.value.into_inner(), &bs[..]);

    // subtract: unknown minus constant
    let expr = Expression::Subtract {
        loc,
        ty: Type::Int(32),
        overflowing: false,
        left: Box::new(Expression::SignExt {
            loc,
            ty: Type::Uint(32),
            expr: Box::new(Expression::FunctionArg {
                loc,
                ty: Type::Uint(16),
                arg_no: 0,
            }),
        }),
        right: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Uint(32),
            value: BigInt::from(7899900),
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    // we can't know anything since the sign extend made L unknown
    assert!(!v.known_bits.all());

    let mut vars = HashMap::new();

    // polkadot: 2 values and 2 values -> 4 values (with dedup)
    let mut val1 = expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(1),
        },
        &vars,
        &ns,
    );

    let val2 = expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(2),
        },
        &vars,
        &ns,
    );

    let mut val3 = expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(3),
        },
        &vars,
        &ns,
    );

    let val4 = expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(4),
        },
        &vars,
        &ns,
    );

    val1.extend(val4);

    vars.insert(0, val1);

    val3.extend(val2);

    vars.insert(1, val3);
    // now we have: var 0 => 1, 4 and var 1 => 3, 2

    let expr = Expression::Subtract {
        loc,
        ty: Type::Int(32),
        overflowing: false,
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(32),
            var_no: 0,
        }),
        right: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(32),
            var_no: 1,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    // { 1, 4 } - { 3, 2 } => { -2, -1, 1, 2 }
    assert_eq!(res.len(), 4);

    let mut cmp_set = HashSet::new();

    cmp_set.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(-2),
        },
        &vars,
        &ns,
    ));
    cmp_set.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(-1),
        },
        &vars,
        &ns,
    ));
    cmp_set.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(1),
        },
        &vars,
        &ns,
    ));
    cmp_set.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(2),
        },
        &vars,
        &ns,
    ));

    assert_eq!(cmp_set, res);

    // test: multiply
    // constants signed
    let expr = Expression::Multiply {
        loc,
        ty: Type::Int(32),
        overflowing: false,
        left: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(123456),
        }),
        right: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Int(32),
            value: BigInt::from(-7899900),
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(v.known_bits.all());

    let mut bs = (123456i64 * -7899900i64).to_le_bytes().to_vec();
    bs.resize(32, 0xff);

    assert_eq!(v.value.into_inner().to_vec(), &bs[..]);

    // constants unsigned
    let expr = Expression::Multiply {
        loc,
        ty: Type::Uint(32),
        overflowing: false,
        left: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Uint(32),
            value: BigInt::from(123456),
        }),
        right: Box::new(Expression::NumberLiteral {
            loc,
            ty: Type::Uint(32),
            value: BigInt::from(7899900),
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(v.known_bits.all());

    let mut bs = (123456i64 * 7899900i64).to_le_bytes().to_vec();
    bs.resize(32, 0);

    assert_eq!(v.value.into_inner(), &bs[..]);

    // multiply two unknowns
    let mut vars = HashMap::new();

    let var1 = expression_values(
        &Expression::FunctionArg {
            loc,
            ty: Type::Uint(64),
            arg_no: 0,
        },
        &vars,
        &ns,
    );

    vars.insert(0, var1);

    let expr = Expression::Multiply {
        loc,
        ty: Type::Uint(64),
        overflowing: false,
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 0,
        }),
        right: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 0,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    let mut cmp_set = HashSet::new();

    cmp_set.insert(Value {
        known_bits: BitArray::new([0u8; 32]),
        value: BitArray::new([0u8; 32]),
        bits: 64,
    });

    assert_eq!(res, cmp_set);

    // multiply a bunch of numbers, known or not
    let mut vars = HashMap::new();

    let mut var1 = expression_values(
        &Expression::ZeroExt {
            loc,
            ty: Type::Uint(64),
            expr: Box::new(Expression::FunctionArg {
                loc,
                ty: Type::Uint(16),
                arg_no: 0,
            }),
        },
        &vars,
        &ns,
    );

    var1.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Uint(64),
            value: BigInt::from(4),
        },
        &vars,
        &ns,
    ));

    vars.insert(0, var1);

    let mut var2 = expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Uint(64),
            value: BigInt::from(3),
        },
        &vars,
        &ns,
    );

    var2.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Uint(64),
            value: BigInt::from(0x20_0000),
        },
        &vars,
        &ns,
    ));

    vars.insert(1, var2);

    let expr = Expression::Multiply {
        loc,
        ty: Type::Uint(64),
        overflowing: false,
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 0,
        }),
        right: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 1,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    // { 3, 0x20_0000 } * { 4, 0xffffUKNOWN }
    assert_eq!(res.len(), 4);

    let mut cmp_set = HashSet::new();

    cmp_set.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Uint(64),
            value: BigInt::from(3 * 4),
        },
        &vars,
        &ns,
    ));
    cmp_set.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Uint(64),
            value: BigInt::from(0x20_0000 * 4),
        },
        &vars,
        &ns,
    ));

    let mut known_bits = BitArray::new([0u8; 32]);
    // 0xffff * 3 = 0x2fffd =17 bits
    known_bits[18..64].fill(true);

    cmp_set.insert(Value {
        known_bits,
        value: BitArray::new([0u8; 32]),
        bits: 64,
    });

    let mut known_bits = BitArray::new([0u8; 32]);
    // 0xffff * 0x2000 = 0x1fffe00000 = 36 bits
    known_bits[37..64].fill(true);

    cmp_set.insert(Value {
        known_bits,
        value: BitArray::new([0u8; 32]),
        bits: 64,
    });

    assert_eq!(cmp_set, res);

    /////////////
    // test: more
    /////////////
    let mut vars = HashMap::new();

    let mut var1 = expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Uint(64),
            value: BigInt::from(102),
        },
        &vars,
        &ns,
    );

    var1.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Uint(64),
            value: BigInt::from(u64::MAX),
        },
        &vars,
        &ns,
    ));

    vars.insert(0, var1);

    let mut var2 = expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Uint(64),
            value: BigInt::from(1),
        },
        &vars,
        &ns,
    );

    var2.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Uint(64),
            value: BigInt::from(0),
        },
        &vars,
        &ns,
    ));

    vars.insert(1, var2);

    // should always be true
    let expr = Expression::More {
        loc,
        signed: false,
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 0,
        }),
        right: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 1,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(v.known_bits[0]);
    assert!(v.value[0]);

    // could be either true for false
    let expr = Expression::More {
        loc,
        signed: true,
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 0,
        }),
        right: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 1,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 2);
    let mut iter = res.iter();
    let v1 = iter.next().unwrap();
    let v2 = iter.next().unwrap();

    assert!(v1.known_bits[0]);
    assert!(v2.known_bits[0]);
    assert!(v1.value[0] ^ v2.value[0]);

    /////////////
    // test: moreequal
    /////////////
    let mut vars = HashMap::new();

    let mut var1 = expression_values(
        &Expression::ZeroExt {
            loc,
            ty: Type::Int(64),
            expr: Box::new(Expression::FunctionArg {
                loc,
                ty: Type::Uint(16),
                arg_no: 0,
            }),
        },
        &vars,
        &ns,
    );

    var1.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(64),
            value: BigInt::from(u64::MAX),
        },
        &vars,
        &ns,
    ));

    vars.insert(0, var1);

    let mut var2 = expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(64),
            value: BigInt::from(3),
        },
        &vars,
        &ns,
    );

    var2.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(64),
            value: BigInt::from(0),
        },
        &vars,
        &ns,
    ));

    vars.insert(1, var2);

    // { 0xUNKNOWN, u64::MAX } >= { 3, 0 }: unknown for 0xUNKNOWN >= 3, else true
    let expr = Expression::MoreEqual {
        loc,
        signed: false,
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 0,
        }),
        right: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 1,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 2);
    assert!(res.iter().any(|v| !v.known_bits[0]));
    assert!(res.iter().any(|v| v.known_bits[0] && v.value[0]));

    // { 0xUNKNOWN, -1 } >= { 3, 0 }: unknown, true or false
    let expr = Expression::MoreEqual {
        loc,
        signed: true,
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 0,
        }),
        right: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 1,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 3);
    assert!(res.iter().any(|v| !v.known_bits[0]));
    assert!(res.iter().any(|v| v.known_bits[0] && v.value[0]));
    assert!(res.iter().any(|v| v.known_bits[0] && !v.value[0]));

    /////////////
    // test: less
    /////////////
    let mut vars = HashMap::new();

    let var1 = expression_values(
        &Expression::Subtract {
            loc,
            ty: Type::Int(64),
            overflowing: false,
            left: Box::new(Expression::ZeroExt {
                loc,
                ty: Type::Int(64),
                expr: Box::new(Expression::FunctionArg {
                    loc,
                    ty: Type::Uint(16),
                    arg_no: 0,
                }),
            }),
            right: Box::new(Expression::NumberLiteral {
                loc,
                ty: Type::Int(64),
                value: BigInt::from(2),
            }),
        },
        &vars,
        &ns,
    );

    vars.insert(0, var1);

    let mut var2 = expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(64),
            value: BigInt::from(-1),
        },
        &vars,
        &ns,
    );

    var2.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(64),
            value: BigInt::from(-4),
        },
        &vars,
        &ns,
    ));

    vars.insert(1, var2);

    // should always be true
    let expr = Expression::Less {
        loc,
        signed: false,
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 0,
        }),
        right: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 1,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(!v.known_bits[0]);
    assert!(!v.value[0]);

    // can be true or false: 0 - 2 < -1, but 2 - 2 is not
    let expr = Expression::Less {
        loc,
        signed: true,
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 0,
        }),
        right: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 1,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(!v.known_bits[0]);
    assert!(!v.value[0]);

    /////////////
    // test: lessequal
    /////////////
    let mut vars = HashMap::new();

    let var1 = expression_values(
        &Expression::ZeroExt {
            loc,
            ty: Type::Int(64),
            expr: Box::new(Expression::FunctionArg {
                loc,
                ty: Type::Uint(16),
                arg_no: 0,
            }),
        },
        &vars,
        &ns,
    );

    vars.insert(0, var1);

    let mut var2 = expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(64),
            value: BigInt::from(-2),
        },
        &vars,
        &ns,
    );

    var2.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(64),
            value: BigInt::from(0),
        },
        &vars,
        &ns,
    ));

    vars.insert(1, var2);

    // true or false
    let expr = Expression::LessEqual {
        loc,
        signed: true,
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 0,
        }),
        right: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 1,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 2);

    let expr = Expression::LessEqual {
        loc,
        signed: false,
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 0,
        }),
        right: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 1,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 2);

    // can be both unknown or true
    let mut cmp_set = HashSet::new();

    // unknown
    cmp_set.insert(Value {
        known_bits: BitArray::new([0u8; 32]),
        value: BitArray::new([0u8; 32]),
        bits: 1,
    });

    let mut known_bits = BitArray::new([0u8; 32]);
    known_bits.set(0, true);

    let mut value = BitArray::new([0u8; 32]);
    value.set(0, true);

    cmp_set.insert(Value {
        known_bits,
        value,
        bits: 1,
    });

    assert_eq!(res, cmp_set);

    /////////////
    // test: equal
    /////////////

    let mut vars = HashMap::new();

    let var1 = expression_values(
        &Expression::ZeroExt {
            loc,
            ty: Type::Int(64),
            expr: Box::new(Expression::FunctionArg {
                loc,
                ty: Type::Uint(16),
                arg_no: 0,
            }),
        },
        &vars,
        &ns,
    );

    vars.insert(0, var1);

    let mut var2 = expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(64),
            value: BigInt::from(0),
        },
        &vars,
        &ns,
    );

    var2.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(64),
            value: BigInt::from(-4),
        },
        &vars,
        &ns,
    ));

    vars.insert(1, var2);

    // should be unkown or false
    let expr = Expression::Equal {
        loc,
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 0,
        }),
        right: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 1,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 2);
    // can be both unknown, false
    let mut cmp_set = HashSet::new();

    // unknown
    cmp_set.insert(Value {
        known_bits: BitArray::new([0u8; 32]),
        value: BitArray::new([0u8; 32]),
        bits: 1,
    });

    let mut known_bits = BitArray::new([0u8; 32]);
    known_bits.set(0, true);

    let value = BitArray::new([0u8; 32]);

    cmp_set.insert(Value {
        known_bits,
        value,
        bits: 1,
    });

    assert_eq!(res, cmp_set);

    /////////////
    // test: notequal
    /////////////

    let mut vars = HashMap::new();

    let var1 = expression_values(
        &Expression::ZeroExt {
            loc,
            ty: Type::Int(64),
            expr: Box::new(Expression::FunctionArg {
                loc,
                ty: Type::Uint(16),
                arg_no: 0,
            }),
        },
        &vars,
        &ns,
    );

    vars.insert(0, var1);

    let mut var2 = expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(64),
            value: BigInt::from(0x1000000),
        },
        &vars,
        &ns,
    );

    var2.extend(expression_values(
        &Expression::NumberLiteral {
            loc,
            ty: Type::Int(64),
            value: BigInt::from(-4),
        },
        &vars,
        &ns,
    ));

    vars.insert(1, var2);

    // should be true
    let expr = Expression::NotEqual {
        loc,
        left: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 0,
        }),
        right: Box::new(Expression::Variable {
            loc,
            ty: Type::Uint(64),
            var_no: 1,
        }),
    };

    let res = expression_values(&expr, &vars, &ns);

    assert_eq!(res.len(), 1);
    let v = res.iter().next().unwrap();

    assert!(v.known_bits[0]);
    assert!(v.value[0]);
}

#[test]
fn signed_multiply_chain() {
    use crate::Target;
    use solang_parser::pt::Loc;

    let ns = Namespace::new(Target::default_polkadot());
    let loc = Loc::Codegen;
    let vars: Variables = HashMap::new();

    // an unknown unsigned value of `from` bits, converted to a signed `to` bits type
    let arg = |from: u16, to: u16| Expression::ZeroExt {
        loc,
        ty: Type::Int(to),
        expr: Box::new(Expression::FunctionArg {
            loc,
            ty: Type::Uint(from),
            arg_no: 0,
        }),
    };
    let multiply = |to: u16, left: Expression, right: Expression| Expression::Multiply {
        loc,
        ty: Type::Int(to),
        overflowing: false,
        left: Box::new(left),
        right: Box::new(right),
    };

    // type, the widths of the three factors, and the width of the result if it fits
    for (to, a, b, c, width) in [
        (64, 16, 16, 16, Some(48)),
        (128, 32, 32, 32, Some(96)),
        (128, 64, 32, 64, None),
        (256, 64, 64, 64, Some(192)),
        (256, 128, 64, 128, None),
    ] {
        let expr = multiply(to, multiply(to, arg(a, to), arg(b, to)), arg(c, to));

        let res = expression_values(&expr, &vars, &ns);

        assert_eq!(res.len(), 1);
        let v = res.iter().next().unwrap();

        assert_eq!(v.bits, to as usize);

        if let Some(width) = width {
            // positive, and nothing is known about the bits which may be set
            assert_eq!(v.sign(), (true, false));
            assert!(v.known_bits[..width].not_any());
            assert!(v.known_bits[width..].all());
            assert!(v.value[width..].not_any());
        } else {
            assert!(v.all_unknown());
        }
    }
}
