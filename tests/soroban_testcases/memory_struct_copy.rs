// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{IntoVal, TryFromVal, Val};

/// Structs and fixed-length arrays are copied from an element of an array or a member of a struct to
/// another place in memory.
const SRC: &str = r#"
contract C {
    struct Item { uint64 id; uint32[2] size; string name; }
    struct Box { uint32 no; Item item; uint64 last; }

    function items() internal pure returns (Item[] memory list) {
        list = new Item[](4);
        for (uint64 i = 0; i < 4; i++) {
            list[i].id = i + 1;
            list[i].size[1] = uint32(i * 10);
            list[i].name = i == 2 ? "third" : "other";
        }
    }

    function rows() internal pure returns (uint64[3][] memory list) {
        list = new uint64[3][](3);
        for (uint64 i = 0; i < 9; i++) {
            list[i / 3][i % 3] = i;
        }
    }

    // Returns the id and the second size, and checks the name
    function values(Item memory item) internal pure returns (uint64, uint64) {
        require(bytes(item.name).length == 5, "name");
        return (item.id, item.size[1]);
    }

    function element_to_element() public pure returns (uint64, uint64) {
        Item[] memory list = items();
        Item[] memory copy = new Item[](2);
        copy[1] = list[2];
        return values(copy[1]);
    }

    function same_array() public pure returns (uint64, uint64) {
        Item[] memory list = items();
        for (uint64 i = 0; i < 3; i++) {
            list[i] = list[i + 1];
        }
        return (list[0].id * 1000 + list[1].id * 100 + list[2].id * 10 + list[3].id, list[1].size[1]);
    }

    function filter() public pure returns (uint64, uint64) {
        Item[] memory list = items();
        Item[] memory even = new Item[](2);
        uint64 count = 0;
        for (uint64 i = 0; i < list.length; i++) {
            if (list[i].id % 2 == 0) {
                even[count] = list[i];
                count++;
            }
        }
        return (even[0].id * 10 + even[1].id, even[1].size[1]);
    }

    function element_to_member() public pure returns (uint64, uint64) {
        Box memory box;
        box.last = 9;
        box.item = items()[2];
        require(box.no == 0 && box.last == 9, "box");
        return values(box.item);
    }

    function member_to_element() public pure returns (uint64, uint64) {
        Box memory box;
        box.item = Item(5, [uint32(6), 7], "fifth");
        Item[2] memory copy;
        copy[0] = box.item;
        return values(copy[0]);
    }

    function member_to_member() public pure returns (uint64, uint64) {
        Box memory from;
        Box memory to;
        from.item = Item(5, [uint32(6), 7], "fifth");
        to.item = from.item;
        to.item.size = from.item.size;
        return values(to.item);
    }

    function struct_literal() public pure returns (uint64, uint64) {
        Item[] memory list = items();
        Box memory box = Box(1, list[2], 9);
        require(box.no == 1 && box.last == 9, "box");
        return values(box.item);
    }

    function array_literal() public pure returns (uint64, uint64) {
        Item[] memory list = items();
        Item[2] memory copy = [list[0], list[2]];
        return values(copy[1]);
    }

    function dynamic_array_literal() public pure returns (uint64, uint64) {
        Item[] memory list = items();
        Item[] memory copy = [list[0], list[2]];
        return values(copy[1]);
    }

    function conditional(bool first) public pure returns (uint64, uint64) {
        Item[] memory list = items();
        Item[] memory copy = new Item[](1);
        copy[0] = first ? list[1] : list[3];
        return values(copy[0]);
    }

    function chained() public pure returns (uint64, uint64) {
        Item[] memory list = items();
        Item[] memory copy = new Item[](2);
        Item memory item = copy[0] = copy[1] = list[3];
        require(item.id == 4 && copy[1].id == 4, "id");
        return values(copy[0]);
    }

    function fixed_array() public pure returns (uint64, uint64) {
        uint64[3][] memory list = rows();
        uint64[3][2] memory copy;
        copy[1] = list[2];
        return (copy[1][0], copy[1][2]);
    }
}"#;

#[test]
fn elements_and_members_are_copied() {
    let runtime = build_solidity(SRC, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let check = |function: &str, args: Vec<Val>, expected: (u64, u64)| {
        let res = runtime.invoke_contract(addr, function, args);
        assert_eq!(
            <(u64, u64)>::try_from_val(env, &res).unwrap(),
            expected,
            "wrong value from {function}()"
        );
    };

    check("element_to_element", vec![], (3, 20));
    check("same_array", vec![], (2344, 20));
    check("filter", vec![], (24, 30));
    check("element_to_member", vec![], (3, 20));
    check("member_to_element", vec![], (5, 7));
    check("member_to_member", vec![], (5, 7));
    check("struct_literal", vec![], (3, 20));
    check("array_literal", vec![], (3, 20));
    check("dynamic_array_literal", vec![], (3, 20));
    check("conditional", vec![true.into_val(env)], (2, 10));
    check("conditional", vec![false.into_val(env)], (4, 30));
    check("chained", vec![], (4, 30));
    check("fixed_array", vec![], (6, 8));
}
