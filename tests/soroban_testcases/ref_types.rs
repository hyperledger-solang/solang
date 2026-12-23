// SPDX-License-Identifier: Apache-2.0

// Soroban storage-ref descriptor model: local storage references to nested
// locations, carried across internal calls (parameters + returns), including
// dynamic-shape cases (different-rooted merges, multi-shape returns, recursion).

use crate::build_solidity;
use soroban_sdk::{contracttype, FromVal, IntoVal, Val};

fn u64v(env: &soroban_sdk::Env, v: u64) -> Val {
    v.into_val(env)
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cell {
    pub a: u64,
    pub b: u64,
}

#[contracttype]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct P {
    pub x: u64,
    pub y: u64,
}

// A pure local alias (no cross-call): declaration + push + element write + read.
#[test]
fn array_local_alias() {
    let runtime = build_solidity(
        r#"
        contract C {
            uint64[][] matrix;
            function setup() public { matrix.push(); matrix[0].push(10); matrix[0].push(20); }
            function go() public returns (uint64) {
                uint64[] storage x = matrix[0];   // nested ref local -> descriptor
                x.push(99);                        // push through the ref
                x[0] = x[0] + 1;                   // 11
                return uint64(matrix[0].length) * 1000 + matrix[0][0] + matrix[0][1] + matrix[0][2];
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);
    let r = runtime.invoke_contract(addr, "go", vec![]);
    // matrix[0] = [11, 20, 99] -> 3*1000 + 11 + 20 + 99
    let expected = u64v(&runtime.env, 3000 + 11 + 20 + 99);
    assert!(expected.shallow_eq(&r));
}

// §9.1 Array: RETURN a nested ref, TAKE it as a param, mutate through it.
#[test]
fn array_push_via_ref() {
    let runtime = build_solidity(
        r#"
        contract ArrayStore {
            uint64[][] matrix;
            function addRow() public { matrix.push(); }
            function appendTo(uint64[] storage row, uint64 v) internal { row.push(v); }
            function rowAt(uint64 i) internal view returns (uint64[] storage) { return matrix[i]; }
            function pushViaRef(uint64 i, uint64 v) public returns (uint64) {
                uint64[] storage row = rowAt(i);
                appendTo(row, v);
                return uint64(matrix[i].length);
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "addRow", vec![]);
    let r = runtime.invoke_contract(
        addr,
        "pushViaRef",
        vec![u64v(&runtime.env, 0), u64v(&runtime.env, 7)],
    );
    assert!(u64v(&runtime.env, 1).shallow_eq(&r));
}

// §9.2 Struct: RETURN a struct ref, TAKE it, mutate a field through it.
#[test]
fn struct_bump_via_ref() {
    let runtime = build_solidity(
        r#"
        contract StructStore {
            struct Item { uint64 id; uint64[] tags; }
            Item[] items;
            function addItem(uint64 id) public { items.push(); items[items.length - 1].id = id; }
            function bumpId(Item storage it) internal { it.id += 1; }
            function itemAt(uint64 i) internal view returns (Item storage) { return items[i]; }
            function bumpViaRef(uint64 i) public returns (uint64) {
                bumpId(itemAt(i));
                return items[i].id;
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "addItem", vec![u64v(&runtime.env, 41)]);
    let r = runtime.invoke_contract(addr, "bumpViaRef", vec![u64v(&runtime.env, 0)]);
    assert!(u64v(&runtime.env, 42).shallow_eq(&r));
}

// §9.5 (a) different-rooted shapes merge at a phi.
#[test]
fn dynamic_merge_shapes() {
    let runtime = build_solidity(
        r#"
        contract DynamicShape {
            struct S { uint64 a; uint64[] f; }
            S s;
            uint64[] arr0;
            function mergeShapes(bool c) public returns (uint64) {
                uint64[] storage y = arr0;
                if (c) y = s.f;
                y.push(7);
                return c ? uint64(s.f.length) : uint64(arr0.length);
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let r0 = runtime.invoke_contract(addr, "mergeShapes", vec![false.into_val(&runtime.env)]);
    assert!(u64v(&runtime.env, 1).shallow_eq(&r0));
    let r1 = runtime.invoke_contract(addr, "mergeShapes", vec![true.into_val(&runtime.env)]);
    assert!(u64v(&runtime.env, 1).shallow_eq(&r1));
}

// A map+field descriptor built as a *local* (no cross-call): push through the ref
// into a mapping->struct-field->array, then read the length directly.
#[test]
fn map_local_ref() {
    let runtime = build_solidity(
        r#"
        contract MapStore {
            struct Item { uint64 id; uint64[] tags; }
            mapping(uint64 => Item) registry;
            function init() public { registry[1].id = 1; }
            function go(uint64 k, uint64 t) public returns (uint64) {
                uint64[] storage s = registry[k].tags;  // map+field, local
                s.push(t);
                return uint64(registry[k].tags.length);
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "init", vec![]);
    let r = runtime.invoke_contract(
        addr,
        "go",
        vec![u64v(&runtime.env, 5), u64v(&runtime.env, 9)],
    );
    assert!(u64v(&runtime.env, 1).shallow_eq(&r));
}

// §9.3 Mapping: RETURN a map-key-rooted struct ref, TAKE its nested array, mutate.
// Exercises the carried map-default (registry[k] is absent, created on write).
#[test]
fn map_tag_via_ref() {
    let runtime = build_solidity(
        r#"
        contract MapStore {
            struct Item { uint64 id; uint64[] tags; }
            mapping(uint64 => Item) registry;
            // Create the mapping's root MapObject (reading an entirely-empty mapping slot
            // traps — a pre-existing Soroban limitation, not specific to storage refs).
            function init() public { registry[1].id = 1; }
            function appendTo(uint64[] storage s, uint64 v) internal { s.push(v); }
            function regItem(uint64 k) internal view returns (Item storage) { return registry[k]; }
            function tagViaRef(uint64 k, uint64 t) public returns (uint64) {
                Item storage it = regItem(k);   // k is still absent -> carried default
                appendTo(it.tags, t);
                return uint64(registry[k].tags.length);
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "init", vec![]);
    let r = runtime.invoke_contract(
        addr,
        "tagViaRef",
        vec![u64v(&runtime.env, 5), u64v(&runtime.env, 9)],
    );
    assert!(u64v(&runtime.env, 1).shallow_eq(&r));
}

// §9.5 (c) recursion through a storage-ref parameter: the descriptor flows as an
// ordinary value across recursive internal calls.
//
// NOTE: genuine *unbounded-depth* path growth (a tree walk) requires a
// self-referential struct type, which does not compile on Soroban today — the
// recursive type overflows codegen independently of storage refs (reproduced with
// direct access, no refs). The descriptor zipper (`desc_store`) handles runtime
// depth by construction; this test demonstrates the ref-param-through-recursion
// half that is expressible.
#[test]
fn ref_param_through_recursion() {
    let runtime = build_solidity(
        r#"
        contract Rec {
            uint64[] data;
            function addN(uint64[] storage s, uint64 n) internal {
                if (n == 0) return;
                s.push(n);
                addN(s, n - 1);   // same descriptor passed down each frame
            }
            function build(uint64 n) public returns (uint64) {
                addN(data, n);
                return uint64(data.length);
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let r = runtime.invoke_contract(addr, "build", vec![u64v(&runtime.env, 4)]);
    assert!(u64v(&runtime.env, 4).shallow_eq(&r));
}

// §9.5 (b) a function returns different shapes on different branches.
#[test]
fn dynamic_multi_shape_return() {
    let runtime = build_solidity(
        r#"
        contract DynamicShape {
            uint64[] small;
            uint64[] large;
            function bucket(uint64 id) internal view returns (uint64[] storage) {
                if (id < 100) return small;
                return large;
            }
            function pushBucket(uint64 id, uint64 v) public returns (uint64) {
                uint64[] storage b = bucket(id);
                b.push(v);
                return id < 100 ? uint64(small.length) : uint64(large.length);
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let r_small = runtime.invoke_contract(
        addr,
        "pushBucket",
        vec![u64v(&runtime.env, 1), u64v(&runtime.env, 5)],
    );
    assert!(u64v(&runtime.env, 1).shallow_eq(&r_small));
    let r_large = runtime.invoke_contract(
        addr,
        "pushBucket",
        vec![u64v(&runtime.env, 200), u64v(&runtime.env, 6)],
    );
    assert!(u64v(&runtime.env, 1).shallow_eq(&r_large));
}

// ---------------------------------------------------------------------------
// Complex / stress tests
// ---------------------------------------------------------------------------

// Depth-2 descriptor: ref-of-ref over a 3-D array (exercises desc_store with 2 steps).
#[test]
fn deep_ref_of_ref_3d() {
    let runtime = build_solidity(
        r#"
        contract Deep {
            uint64[][][] cube;
            function setup() public { cube.push(); cube[0].push(); cube[0][0].push(1); }
            function go() public returns (uint64) {
                uint64[][] storage plane = cube[0];   // 1-step ref
                uint64[] storage row = plane[0];      // ref-of-ref -> 2-step
                row.push(2);                          // cube[0][0] = [1,2]
                row[0] = 9;                           // cube[0][0] = [9,2]
                return uint64(cube[0][0].length) * 100 + cube[0][0][0] * 10 + cube[0][0][1];
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);
    let r = runtime.invoke_contract(addr, "go", vec![]);
    assert!(u64v(&runtime.env, 292).shallow_eq(&r)); // 2*100 + 9*10 + 2
}

// Freezing: the index is captured at declaration; mutating it afterwards must not move the ref.
#[test]
fn ref_index_frozen() {
    let runtime = build_solidity(
        r#"
        contract Freeze {
            uint64[][] m;
            function setup() public { m.push(); m.push(); m[0].push(10); m[1].push(20); }
            function go() public returns (uint64) {
                uint64 i = 0;
                uint64[] storage x = m[i];   // freeze i = 0
                i = 1;                        // must not affect x
                x.push(99);                   // -> m[0]
                return uint64(m[0].length) * 10 + uint64(m[1].length);
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);
    let r = runtime.invoke_contract(addr, "go", vec![]);
    assert!(u64v(&runtime.env, 21).shallow_eq(&r)); // m[0] len 2, m[1] len 1
}

// Aliasing: two refs to the same location; each op round-trips through storage.
#[test]
fn two_refs_same_location() {
    let runtime = build_solidity(
        r#"
        contract Alias {
            uint64[][] m;
            function setup() public { m.push(); m[0].push(5); }
            function go() public returns (uint64) {
                uint64[] storage a = m[0];
                uint64[] storage b = m[0];
                a.push(6);   // [5,6]
                b.push(7);   // b sees a's write via storage -> [5,6,7]
                return uint64(m[0].length) * 10 + m[0][2];
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);
    let r = runtime.invoke_contract(addr, "go", vec![]);
    assert!(u64v(&runtime.env, 37).shallow_eq(&r)); // len 3, [2]=7
}

// pop / element-incdec / element-delete through a ref. Kept as separate tests (one
// stack-heavy desc op each) because several in one call exhaust the 2 MiB test-thread
// stack — a harness limit (see reference_soroban_deep_nesting_stack), not a codegen bug.
#[test]
fn ref_pop() {
    let runtime = build_solidity(
        r#"contract Ops { uint64[][] m;
            function setup() public { m.push(); m[0].push(10); m[0].push(20); m[0].push(30); }
            function go() public returns (uint64) {
                uint64[] storage x = m[0]; x.pop(); return uint64(m[0].length) * 10 + m[0][1]; } }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);
    assert!(u64v(&runtime.env, 40).shallow_eq(&runtime.invoke_contract(addr, "go", vec![])));
    // len 2, [1]=20
}
#[test]
fn ref_element_incdec() {
    let runtime = build_solidity(
        r#"contract Ops { uint64[][] m;
            function setup() public { m.push(); m[0].push(10); m[0].push(20); }
            function go() public returns (uint64) {
                uint64[] storage x = m[0]; x[1]++; return m[0][1]; } }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);
    assert!(u64v(&runtime.env, 21).shallow_eq(&runtime.invoke_contract(addr, "go", vec![])));
}
#[test]
fn ref_element_delete() {
    let runtime = build_solidity(
        r#"contract Ops { uint64[][] m;
            function setup() public { m.push(); m[0].push(10); m[0].push(20); }
            function go() public returns (uint64) {
                uint64[] storage x = m[0]; delete x[0]; return uint64(m[0].length) * 100 + m[0][0] * 10 + m[0][1]; } }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);
    assert!(u64v(&runtime.env, 220).shallow_eq(&runtime.invoke_contract(addr, "go", vec![])));
    // len 2, [0,20]
}

// A ref passed through two internal-call frames, with a length read through the ref.
#[test]
fn ref_two_level_param() {
    let runtime = build_solidity(
        r#"
        contract Chain {
            uint64[][] m;
            function setup() public { m.push(); m[0].push(1); }
            function inner(uint64[] storage s) internal returns (uint64) {
                s.push(2);
                return uint64(s.length);
            }
            function outer(uint64[] storage s) internal returns (uint64) {
                return inner(s);
            }
            function go() public returns (uint64) { return outer(m[0]); }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);
    let r = runtime.invoke_contract(addr, "go", vec![]);
    assert!(u64v(&runtime.env, 2).shallow_eq(&r));
}

// Struct ref: write multiple scalar fields + push a nested array, read some back through the ref.
#[test]
fn struct_ref_multi_field() {
    let runtime = build_solidity(
        r#"
        contract Struct2 {
            struct P { uint64 x; uint64 y; uint64[] tags; }
            P[] ps;
            function setup() public { ps.push(); }
            function go() public returns (uint64) {
                P storage p = ps[0];
                p.x = 5;             // scalar field write through the ref
                p.tags.push(9);      // nested array push through the ref
                return ps[0].x * 10 + uint64(ps[0].tags.length);  // direct read-back
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);
    let r = runtime.invoke_contract(addr, "go", vec![]);
    assert!(u64v(&runtime.env, 51).shallow_eq(&r)); // 5*10 + 1
}

// A ref re-declared/re-bound on each loop iteration.
#[test]
fn ref_rebound_in_loop() {
    let runtime = build_solidity(
        r#"
        contract Loop {
            uint64[][] m;
            function setup() public { m.push(); m.push(); }
            function go() public returns (uint64) {
                for (uint64 i = 0; i < 2; i++) {
                    uint64[] storage x = m[i];   // re-bound each iteration
                    x.push(i + 10);
                }
                return uint64(m[0].length) * 10 + uint64(m[1].length) + m[0][0] + m[1][0];
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);
    let r = runtime.invoke_contract(addr, "go", vec![]);
    assert!(u64v(&runtime.env, 32).shallow_eq(&r)); // (1*10 + 1) + (10 + 11)
}

// Top-level 0-step ref to a 2-D array: push a row through it, then push into that row via a subscript.
#[test]
fn toplevel_nested_array_ref() {
    let runtime = build_solidity(
        r#"
        contract Nested {
            uint64[][] m;
            function go() public returns (uint64) {
                uint64[][] storage mref = m;   // 0-step descriptor
                mref.push();                   // m = [[]]
                mref[0].push(42);              // m[0] = [42]
                return uint64(m.length) * 100 + uint64(m[0].length) * 10 + m[0][0];
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let r = runtime.invoke_contract(addr, "go", vec![]);
    assert!(u64v(&runtime.env, 152).shallow_eq(&r)); // len 1, [0].len 1, [0][0]=42
}

// 2-D struct array: setup/set/get, and `update` takes a ref to the 1-D row array
// (grid[i]) and writes a whole struct through it.
#[test]
fn struct_grid_ref_update() {
    let runtime = build_solidity(
        r#"
        contract Grid {
            struct Cell { uint64 a; uint64 b; }
            Cell[][] grid;

            // init a rows x cols grid of default cells
            function setup(uint64 rows, uint64 cols) public {
                for (uint64 i = 0; i < rows; i++) {
                    grid.push();
                    for (uint64 j = 0; j < cols; j++) {
                        grid[i].push();
                    }
                }
            }

            function set(uint64 i, uint64 j, Cell memory c) public { grid[i][j] = c; }

            function get(uint64 i, uint64 j) public view returns (Cell memory) { return grid[i][j]; }

            // take a ref to the 1-D row array, then write the struct through the ref
            function update(uint64 i, Cell memory c) public {
                Cell[] storage row = grid[i];
                row[0] = c;
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    runtime.invoke_contract(addr, "setup", vec![u64v(env, 2), u64v(env, 2)]);

    // set(0,1,{5,6}); get(0,1) == {5,6}
    let c1 = Cell { a: 5, b: 6 };
    runtime.invoke_contract(
        addr,
        "set",
        vec![u64v(env, 0), u64v(env, 1), c1.clone().into_val(env)],
    );
    let got = runtime.invoke_contract(addr, "get", vec![u64v(env, 0), u64v(env, 1)]);
    assert_eq!(Cell::from_val(env, &got), c1);

    // update(1,{7,8}) writes grid[1][0] via the row ref; get(1,0) == {7,8}
    let c2 = Cell { a: 7, b: 8 };
    runtime.invoke_contract(addr, "update", vec![u64v(env, 1), c2.clone().into_val(env)]);
    let got2 = runtime.invoke_contract(addr, "get", vec![u64v(env, 1), u64v(env, 0)]);
    assert_eq!(Cell::from_val(env, &got2), c2);

    // the untouched cell grid[1][1] is still the default {0,0}
    let got3 = runtime.invoke_contract(addr, "get", vec![u64v(env, 1), u64v(env, 1)]);
    assert_eq!(Cell::from_val(env, &got3), Cell { a: 0, b: 0 });
}

// ---------------------------------------------------------------------------
// Phase 2: runtime durability — refs into temporary / instance storage must
// load/store at the rooting var's durability (read from the descriptor's tag),
// not a hardcoded persistent.
// ---------------------------------------------------------------------------

// Local ref into a `temporary` nested array: mutate through the ref, read back direct.
#[test]
fn ref_temporary_local() {
    let runtime = build_solidity(
        r#"contract Dur {
            uint64[][] temporary tmat;
            function setup() public { tmat.push(); tmat[0].push(1); }
            function go() public returns (uint64) {
                uint64[] storage x = tmat[0]; x.push(10);
                return uint64(tmat[0].length) * 100 + tmat[0][1];
            } }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);
    assert!(u64v(&runtime.env, 210).shallow_eq(&runtime.invoke_contract(addr, "go", vec![])));
    // len 2, [1]=10
}

// Local ref into an `instance` nested array.
#[test]
fn ref_instance_local() {
    let runtime = build_solidity(
        r#"contract Dur {
            uint64[][] instance imat;
            function setup() public { imat.push(); imat[0].push(2); }
            function go() public returns (uint64) {
                uint64[] storage x = imat[0]; x.push(20);
                return uint64(imat[0].length) * 100 + imat[0][1];
            } }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);
    assert!(u64v(&runtime.env, 220).shallow_eq(&runtime.invoke_contract(addr, "go", vec![])));
    // len 2, [1]=20
}

// The durability tag survives crossing an internal-call boundary: a temporary ref is
// passed as a parameter and the callee stores at the correct (temporary) durability.
#[test]
fn ref_temporary_via_param() {
    let runtime = build_solidity(
        r#"contract Dur {
            uint64[][] temporary tmat;
            function setup() public { tmat.push(); tmat[0].push(1); }
            function appendTo(uint64[] storage s, uint64 v) internal { s.push(v); }
            function go() public returns (uint64) {
                appendTo(tmat[0], 11);
                return uint64(tmat[0].length) * 100 + tmat[0][1];
            } }"#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    runtime.invoke_contract(addr, "setup", vec![]);
    assert!(u64v(&runtime.env, 211).shallow_eq(&runtime.invoke_contract(addr, "go", vec![])));
    // len 2, [1]=11
}

// ---------------------------------------------------------------------------
// Phase 3: bytes storage refs — push / subscript read+write through a `bytes storage` ref.
// ---------------------------------------------------------------------------

// §9.4 bytes ref: RETURN a bytes ref (chunks[i]), TAKE it as a param, push a byte through it.
#[test]
fn bytes_push_via_ref() {
    let runtime = build_solidity(
        r#"
        contract BytesRef {
            bytes[] chunks;
            function addChunk() public { chunks.push(); }
            function pushByte(bytes storage s, bytes1 b) internal { s.push(b); }
            function chunkAt(uint64 i) internal view returns (bytes storage) { return chunks[i]; }
            function appendViaRef(uint64 i) public returns (uint64) {
                bytes storage s = chunkAt(i);
                pushByte(s, 0xAB);
                return uint64(chunks[i].length);
            }
            function firstIsAB(uint64 i) public view returns (bool) {
                return chunks[i][0] == 0xAB;
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    runtime.invoke_contract(addr, "addChunk", vec![]);
    // push 0xAB into chunks[0] via the ref; length == 1
    let r = runtime.invoke_contract(addr, "appendViaRef", vec![u64v(env, 0)]);
    assert!(u64v(env, 1).shallow_eq(&r));
    // chunks[0][0] == 0xAB
    let b = runtime.invoke_contract(addr, "firstIsAB", vec![u64v(env, 0)]);
    assert!(bool::from_val(env, &b));
}

// Byte subscript read + write through a bytes ref (soroban_bytes_subscript_read/_write).
#[test]
fn bytes_subscript_via_ref() {
    let runtime = build_solidity(
        r#"
        contract BytesRef {
            bytes[] chunks;
            function setup() public { chunks.push(); chunks[0].push(0x11); chunks[0].push(0x22); }
            function writeViaRef(uint64 i) public {
                bytes storage s = chunks[i];
                s[1] = 0x99;              // byte write through the ref
            }
            function checkViaRef(uint64 i) public view returns (bool) {
                bytes storage s = chunks[i];
                return s[1] == 0x99;      // byte read through the ref
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    runtime.invoke_contract(addr, "setup", vec![]);
    runtime.invoke_contract(addr, "writeViaRef", vec![u64v(env, 0)]);
    let r = runtime.invoke_contract(addr, "checkViaRef", vec![u64v(env, 0)]);
    assert!(bool::from_val(env, &r));
}

// ---------------------------------------------------------------------------
// Extra complex tests: heavy re-pointing, returned-ref-as-param, nested updates.
// ---------------------------------------------------------------------------

// (1) The ref is re-pointed several times, including a conditional re-point that
// phi-merges two descriptors, before a single mutation.
#[test]
fn ref_repointed_many_times() {
    let runtime = build_solidity(
        r#"
        contract Multi {
            uint64[][] m;
            function setup() public { m.push(); m.push(); m.push(); }
            function go(uint64 pick) public returns (uint64) {
                uint64[] storage x = m[0];
                x = m[1];
                x = m[2];
                if (pick == 1) { x = m[1]; }   // conditional re-point -> phi of descriptors
                x.push(7);                      // mutate whichever x points at
                return uint64(m[1].length) * 10 + uint64(m[2].length);
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    runtime.invoke_contract(addr, "setup", vec![]);
    // pick==1 -> x=m[1]: m[1] len 1, m[2] len 0 -> 10
    assert!(u64v(env, 10).shallow_eq(&runtime.invoke_contract(addr, "go", vec![u64v(env, 1)])));
}

#[test]
fn ref_repointed_takes_last() {
    let runtime = build_solidity(
        r#"
        contract Multi {
            uint64[][] m;
            function setup() public { m.push(); m.push(); m.push(); }
            function go() public returns (uint64) {
                uint64[] storage x = m[0];
                x = m[1];
                x = m[2];       // final target
                x.push(7);
                return uint64(m[0].length) * 100 + uint64(m[1].length) * 10 + uint64(m[2].length);
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    runtime.invoke_contract(addr, "setup", vec![]);
    // only m[2] got the push -> 0*100 + 0*10 + 1 = 1
    assert!(u64v(env, 1).shallow_eq(&runtime.invoke_contract(addr, "go", vec![])));
}

// (2) A ref is RETURNED by one internal fn and passed DIRECTLY as a param to another.
#[test]
fn ref_returned_then_param() {
    let runtime = build_solidity(
        r#"
        contract Chain {
            uint64[][] m;
            function setup() public { m.push(); m[0].push(1); }
            function pick(uint64 i) internal view returns (uint64[] storage) { return m[i]; }
            function bump(uint64[] storage s) internal { s.push(2); }
            function go() public returns (uint64) {
                bump(pick(0));          // returned ref flows straight into a param
                return uint64(m[0].length);
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    runtime.invoke_contract(addr, "setup", vec![]);
    assert!(u64v(env, 2).shallow_eq(&runtime.invoke_contract(addr, "go", vec![])));
    // [1,2]
}

// (3) A struct ref updates both a nested scalar field and a nested array element through it.
#[test]
fn ref_nested_field_and_index_update() {
    let runtime = build_solidity(
        r#"
        contract DeepUpd {
            struct Inner { uint64 x; uint64[] vals; }
            struct Outer { uint64 id; Inner inner; }
            Outer[] items;
            function setup() public {
                items.push();
                items[0].inner.vals.push(10);
                items[0].inner.vals.push(20);
            }
            function go() public returns (uint64) {
                Outer storage o = items[0];
                o.inner.x = 5;            // nested field write through the ref
                o.inner.vals[1] = 99;     // nested array-index write through the ref
                return uint64(items[0].inner.x) * 100 + items[0].inner.vals[1];
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    runtime.invoke_contract(addr, "setup", vec![]);
    assert!(u64v(env, 599).shallow_eq(&runtime.invoke_contract(addr, "go", vec![])));
    // 5*100 + 99
}

// (4) A NESTED ref (a struct-field array) is returned, then passed as a param and mutated.
#[test]
fn ref_nested_returned_to_param() {
    let runtime = build_solidity(
        r#"
        contract NestedChain {
            struct S { uint64 id; uint64[] a; }
            S[] items;
            function setup() public { items.push(); }
            function fieldAt(uint64 i) internal view returns (uint64[] storage) { return items[i].a; }
            function fill(uint64[] storage s) internal { s.push(1); }
            function go() public returns (uint64) {
                fill(fieldAt(0));        // nested field ref: returned -> param -> mutated
                return uint64(items[0].a.length);
            }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    runtime.invoke_contract(addr, "setup", vec![]);
    assert!(u64v(env, 1).shallow_eq(&runtime.invoke_contract(addr, "go", vec![])));
    assert!(u64v(env, 2).shallow_eq(&runtime.invoke_contract(addr, "go", vec![])));
}

// Three top-level arrays, one ref re-pointed to each in turn with a write after every
// re-point (r = a; r[k1]=v1; r = b; r[k2]=v2; r = c; r[k3]=v3).
#[test]
fn set_via_single_repointed_ref() {
    let runtime = build_solidity(
        r#"
        contract Three {
            uint64[] a;
            uint64[] b;
            uint64[] c;
            function set_up() public {
                for (uint64 i = 0; i < 10; i++) { a.push(0); b.push(0); c.push(0); }
            }
            function set(uint64 k1, uint64 v1, uint64 k2, uint64 v2, uint64 k3, uint64 v3) public {
                uint64[] storage r = a;
                r[k1] = v1;
                r = b;
                r[k2] = v2;
                r = c;
                r[k3] = v3;
            }
            function get_a(uint64 i) public view returns (uint64) { return a[i]; }
            function get_b(uint64 i) public view returns (uint64) { return b[i]; }
            function get_c(uint64 i) public view returns (uint64) { return c[i]; }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    runtime.invoke_contract(addr, "set_up", vec![]);
    runtime.invoke_contract(
        addr,
        "set",
        vec![
            u64v(env, 2), u64v(env, 100),
            u64v(env, 5), u64v(env, 200),
            u64v(env, 9), u64v(env, 300),
        ],
    );
    assert!(u64v(env, 100).shallow_eq(&runtime.invoke_contract(addr, "get_a", vec![u64v(env, 2)])));
    assert!(u64v(env, 200).shallow_eq(&runtime.invoke_contract(addr, "get_b", vec![u64v(env, 5)])));
    assert!(u64v(env, 300).shallow_eq(&runtime.invoke_contract(addr, "get_c", vec![u64v(env, 9)])));
    // untouched entries stay 0
    assert!(u64v(env, 0).shallow_eq(&runtime.invoke_contract(addr, "get_a", vec![u64v(env, 0)])));
    assert!(u64v(env, 0).shallow_eq(&runtime.invoke_contract(addr, "get_b", vec![u64v(env, 0)])));
}



// Three arrays, a re-pointed ref passed into a helper that writes through the ref
// param (`set_s(r, idx, val)` => `arr[idx] = val`), driven over all 10 indices.
#[test]
fn set_via_ref_param_three_arrays() {
    let runtime = build_solidity(
        r#"
        contract Three {
            uint64[] a;
            uint64[] b;
            uint64[] c;
            function set_up() public {
                for (uint64 i = 0; i < 10; i++) { a.push(0); b.push(0); c.push(0); }
            }
            function set_s(uint64[] storage arr, uint64 idx, uint64 val) internal {
                arr[idx] = val;
            }
            function set(uint64 k1, uint64 v1, uint64 k2, uint64 v2, uint64 k3, uint64 v3) public {
                uint64[] storage r = a;
                set_s(r, k1, v1);
                r = b;
                set_s(r, k2, v2);
                r = c;
                set_s(r, k3, v3);
            }
            function get_a(uint64 i) public view returns (uint64) { return a[i]; }
            function get_b(uint64 i) public view returns (uint64) { return b[i]; }
            function get_c(uint64 i) public view returns (uint64) { return c[i]; }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    runtime.invoke_contract(addr, "set_up", vec![]);

    for i in 0u64..10 {
        let t = 10u64.pow(i as u32);
        runtime.invoke_contract(
            addr,
            "set",
            vec![
                u64v(env, i), u64v(env, t),
                u64v(env, i), u64v(env, 2 * t),
                u64v(env, i), u64v(env, 4 * t),
            ],
        );
    }

    for i in 0u64..10 {
        let t = 10u64.pow(i as u32);
        assert!(u64v(env, t).shallow_eq(&runtime.invoke_contract(addr, "get_a", vec![u64v(env, i)])));
        assert!(u64v(env, 2 * t).shallow_eq(&runtime.invoke_contract(addr, "get_b", vec![u64v(env, i)])));
        assert!(u64v(env, 4 * t).shallow_eq(&runtime.invoke_contract(addr, "get_c", vec![u64v(env, i)])));
    }
}

// Struct version of set_via_ref_param_three_arrays: `set_s` writes TWO nested fields
// (arr[idx].x, arr[idx].y) through the re-pointed ref param — nested access from a ref.
#[test]
fn set_struct_fields_via_ref_param() {
    let runtime = build_solidity(
        r#"
        contract Three {
            struct P { uint64 x; uint64 y; }
            P[] a;
            P[] b;
            P[] c;
            function set_up() public {
                for (uint64 i = 0; i < 10; i++) { a.push(); b.push(); c.push(); }
            }
            // write two nested struct fields through the ref param
            function set_s(P[] storage arr, uint64 idx, uint64 v1, uint64 v2) internal {
                arr[idx].x = v1;
                arr[idx].y = v2;
            }
            function set(uint64 k1, uint64 v1, uint64 k2, uint64 v2, uint64 k3, uint64 v3) public {
                P[] storage r = a;
                set_s(r, k1, v1, v1 + 1);
                r = b;
                set_s(r, k2, v2, v2 + 1);
                r = c;
                set_s(r, k3, v3, v3 + 1);
            }
            function get_a(uint64 i) public view returns (P memory) { return a[i]; }
            function get_b(uint64 i) public view returns (P memory) { return b[i]; }
            function get_c(uint64 i) public view returns (P memory) { return c[i]; }
        }
        "#,
        |_| {},
    );
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;
    runtime.invoke_contract(addr, "set_up", vec![]);

    for i in 0u64..10 {
        let t = 10u64.pow(i as u32);
        runtime.invoke_contract(
            addr,
            "set",
            vec![
                u64v(env, i), u64v(env, t),
                u64v(env, i), u64v(env, 2 * t),
                u64v(env, i), u64v(env, 4 * t),
            ],
        );
    }

    for i in 0u64..10 {
        let t = 10u64.pow(i as u32);
        let ga = runtime.invoke_contract(addr, "get_a", vec![u64v(env, i)]);
        let gb = runtime.invoke_contract(addr, "get_b", vec![u64v(env, i)]);
        let gc = runtime.invoke_contract(addr, "get_c", vec![u64v(env, i)]);
        assert_eq!(P::from_val(env, &ga), P { x: t, y: t + 1 });
        assert_eq!(P::from_val(env, &gb), P { x: 2 * t, y: 2 * t + 1 });
        assert_eq!(P::from_val(env, &gc), P { x: 4 * t, y: 4 * t + 1 });
    }
}
