// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{FromVal, Val};

/// Call each function and check the `uint64` it returns.
fn check(src: &str, expected: &[(&str, u64)]) {
    let runtime = build_solidity(src, |_| {});
    let addr = runtime.contracts.last().unwrap();

    for (function, value) in expected {
        let res: Val = runtime.invoke_contract(addr, function, vec![]);
        assert_eq!(
            u64::from_val(&runtime.env, &res),
            *value,
            "wrong value from {function}()"
        );
    }
}

#[test]
fn call_function_and_getter() {
    check(
        r#"
        contract C {
            uint64 public n = 4;
            uint64[] public list;
            mapping(uint64 => mapping(uint64 => uint64)) public m;

            function add(uint64 a) external returns (uint64) {
                n += a;
                return n;
            }

            function split(uint64 a) external pure returns (uint64, bool, uint64) {
                return (a / 10, true, a % 10);
            }

            function call() public returns (uint64) { return this.add(7) * 100 + n; }
            function no_result() public returns (uint64) { this.add(1); return n; }
            function from_address() public returns (uint64) { return C(address(this)).add(8); }
            function with_gas() public returns (uint64) { return this.add{gas: 5000}(1); }

            function getters() public returns (uint64) {
                list.push(3);
                list.push(5);
                m[1][2] = 6;
                return this.list(1) * 10 + this.m(1, 2);
            }

            function several_results() public view returns (uint64) {
                (uint64 a, bool b, uint64 c) = this.split(42);
                return b ? c * 10 + a : 0;
            }
        }"#,
        &[
            ("call", 1111),
            ("no_result", 12),
            ("from_address", 20),
            ("with_gas", 21),
            ("getters", 56),
            ("several_results", 24),
        ],
    );
}

/// The arguments of an external call are copies, for an internal call they are references.
#[test]
fn arguments_are_copied() {
    check(
        r#"
        contract C {
            struct S {
                uint64 a;
                uint64[] list;
            }

            function array(uint64[] memory v) public pure returns (uint64) { v[0] = 9; return v[1]; }
            function nested(uint64[2][] memory v) public pure { v[1][0] = 9; }
            function text(string memory v) public pure { bytes(v)[0] = "j"; }

            function record(S memory v) public pure returns (S memory) {
                v.a += 1;
                v.list[0] = 9;
                return v;
            }

            function test_array() public view returns (uint64) {
                uint64[] memory v = new uint64[](2);
                v[0] = 1;
                v[1] = 5;
                uint64 r = this.array(v);
                uint64 before = v[0];
                array(v);
                return r * 100 + before * 10 + v[0];
            }

            function test_nested() public view returns (uint64) {
                uint64[2][] memory v = new uint64[2][](2);
                this.nested(v);
                return v[1][0];
            }

            function test_text() public view returns (uint64) {
                string memory v = "hello";
                this.text(v);
                return bytes(v)[0] == "h" ? 1 : 0;
            }

            function first(string memory v, bytes memory w) public pure returns (uint64) {
                uint64 r = uint64(uint8(bytes(v)[0])) * 100 + uint8(w[0]);
                bytes(v)[0] = "j";
                w[0] = 0x09;
                return r;
            }

            function test_literals() public view returns (uint64) {
                uint64 sum = 0;
                for (uint64 i = 0; i < 2; i++) {
                    sum += this.first("hello", hex"0708");
                }
                return sum;
            }

            function test_record() public view returns (uint64) {
                S memory v = S(1, new uint64[](1));
                S memory r = this.record(v);
                return v.a * 1000 + v.list[0] * 100 + r.a * 10 + r.list[0];
            }
        }"#,
        &[
            ("test_array", 519),
            ("test_nested", 0),
            ("test_text", 1),
            ("test_literals", 20814),
            ("test_record", 1029),
        ],
    );
}

#[test]
fn call_the_overriding_function() {
    check(
        r#"
        interface Named { function id() external returns (uint64); }
        interface NotInherited { function twice(uint64 a) external returns (uint64); }

        abstract contract Base is Named {
            function f() public virtual returns (uint64) { return 1; }
            function call_f() public returns (uint64) { return this.f(); }
            function call_id() public returns (uint64) { return Named(address(this)).id(); }
        }

        contract C is Base {
            function f() public override returns (uint64) { return 2; }
            function id() external override returns (uint64) { return 3; }
            function twice(uint64 a) external returns (uint64) { return a * 2; }

            function not_inherited() public returns (uint64) {
                return NotInherited(address(this)).twice(21);
            }
        }"#,
        &[("call_f", 2), ("call_id", 3), ("not_inherited", 42)],
    );
}

#[test]
fn modifiers_and_recursion() {
    check(
        r#"
        contract C {
            uint64 n;

            modifier count(uint64 k) { n += k; _; n *= 2; }

            function f(uint64 a) external count(3) returns (uint64) { n += a; return n; }
            function sum(uint64 a) external returns (uint64) {
                return a == 0 ? 0 : a + this.sum(a - 1);
            }

            function with_modifier() public returns (uint64) { return this.f(4) * 100 + n; }
            function recursive() public returns (uint64) { return this.sum(5); }
        }"#,
        &[("with_modifier", 714), ("recursive", 15)],
    );
}

#[test]
#[should_panic(expected = "HostError")]
fn revert_is_passed_on() {
    let runtime = build_solidity(
        r#"
        contract C {
            function f(uint64 a) external pure returns (uint64) {
                require(a > 5, "too small");
                return a;
            }

            function call() public view returns (uint64) { return this.f(4); }
        }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let _: Val = runtime.invoke_contract(addr, "call", vec![]);
}
