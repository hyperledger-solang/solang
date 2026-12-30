// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, IntoVal};

/// `push()` without an argument returns the new element: a reference if it is assigned, else its
/// value, which is zero
#[test]
fn elements_with_value_type() {
    let runtime = build_solidity(
        r#"contract C {
            uint64 first = 9;
            uint64[] list;
            mapping(uint64 => uint32[]) map;
            bytes data;

            function add(uint64 value) public returns (uint64) {
                list.push() = value;
                return list[list.length - 1];
            }

            function value() public returns (uint64, uint64) {
                uint64 res = list.push();
                return (res, list.push() + 5);
            }

            function others() public returns (uint32, bool, uint32) {
                map[4].push() = 7;
                data.push() = 0x41;
                uint32 other;
                (map[4].push(), other) = (8, 3);

                return (map[4][0] * 10 + map[4][1], data[0] == 0x41, other);
            }

            function length() public returns (uint64) {
                return uint64(list.length);
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    for value in [42u64, 23] {
        let res = runtime.invoke_contract(addr, "add", vec![value.into_val(env)]);
        assert_eq!(u64::from_val(env, &res), value);
    }

    let res = runtime.invoke_contract(addr, "value", vec![]);
    assert_eq!(<(u64, u64)>::from_val(env, &res), (0, 5));

    let res = runtime.invoke_contract(addr, "others", vec![]);
    assert_eq!(<(u32, bool, u32)>::from_val(env, &res), (78, true, 3));

    let res = runtime.invoke_contract(addr, "length", vec![]);
    assert_eq!(u64::from_val(env, &res), 4);
}

/// The members of a new struct can be assigned directly
#[test]
fn elements_with_struct_type() {
    let runtime = build_solidity(
        r#"contract C {
            struct Point { uint32 x; uint32 y; }
            struct Shape { uint32 id; Point center; uint32[2] size; Point[] corners; }

            uint64 first = 9;
            Point[] points;
            mapping(uint32 => Shape[]) shapes;

            function add() public returns (uint32, uint32, uint32) {
                points.push(Point(1, 2));
                points.push(Point(3, 4));
                points.push().y = 7;

                return (
                    points[0].x * 10 + points[0].y,
                    points[1].x * 10 + points[1].y,
                    points[2].x * 10 + points[2].y
                );
            }

            // the element is pushed once
            function operators() public returns (uint32, uint32, uint32) {
                points.push().x += 5;
                points.push().y++;

                return (uint32(points.length), points[3].x, points[4].y);
            }

            function nested() public returns (uint32, uint32, uint32) {
                shapes[3].push().center.y = 1;
                shapes[3].push().size[1] = 2;
                shapes[3].push().corners.push().x = 3;
                shapes[3].push().corners.push(Point(4, 5));
                shapes[3].push() = Shape(6, Point(0, 0), [uint32(0), 0], new Point[](0));

                return (
                    uint32(shapes[3].length),
                    shapes[3][0].center.y * 10 + shapes[3][1].size[1],
                    shapes[3][2].corners[0].x * 100 + shapes[3][3].corners[0].y * 10 + shapes[3][4].id
                );
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    for (function, expected) in [
        ("add", (12, 34, 7)),
        ("operators", (5, 5, 1)),
        ("nested", (5, 12, 356)),
    ] {
        let res = runtime.invoke_contract(addr, function, vec![]);
        assert_eq!(<(u32, u32, u32)>::from_val(env, &res), expected);
    }
}

/// `push()` on an array of arrays returns the new inner array
#[test]
fn elements_with_array_type() {
    let runtime = build_solidity(
        r#"contract C {
            uint64 first = 9;
            uint32[][] rows;
            uint32[2][] pairs;

            function add() public returns (uint32, uint32, uint32, uint32) {
                rows.push().push() = 4;
                rows.push().push(5);
                rows.push();
                pairs.push()[1] = 6;

                return (
                    uint32(rows.length),
                    rows[0][0] * 10 + rows[1][0],
                    uint32(rows[2].length) + uint32(rows.push().length),
                    pairs[0][0] * 10 + pairs[0][1]
                );
            }
        }"#,
        |_| {},
    );

    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let res = runtime.invoke_contract(addr, "add", vec![]);
    assert_eq!(<(u32, u32, u32, u32)>::from_val(env, &res), (3, 45, 0, 6));
}
