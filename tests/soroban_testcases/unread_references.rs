// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::FromVal;

// A write through a local variable which refers to other data was removed if the variable is never
// read, unless the reference was already in the initializer of the variable.

#[test]
fn write_through_memory_reference() {
    let runtime = build_solidity(
        r#"contract C {
    struct Item {
        uint64 count;
        uint64 price;
    }

    struct Order {
        uint64 id;
        uint64[] amounts;
    }

    function assigned_later() public returns (uint64) {
        Item[] memory items = new Item[](2);
        Item memory item;
        item = items[1];
        item.count = 4;
        return items[1].count;
    }

    function assigned_in_branch(bool use_first) public returns (uint64) {
        Item[] memory items = new Item[](2);
        Item memory item;
        if (use_first) {
            item = items[0];
        } else {
            item = items[1];
        }
        item.count = 4;
        return items[0].count * 10 + items[1].count;
    }

    function first() public returns (uint64) {
        return assigned_in_branch(true);
    }

    function second() public returns (uint64) {
        return assigned_in_branch(false);
    }

    function assigned_again() public returns (uint64) {
        uint64[] memory values = new uint64[](2);
        uint64[] memory other = new uint64[](2);
        other = values;
        other[1] = 5;
        return values[1];
    }

    function same(Item memory item) internal returns (Item memory, uint64) {
        return (item, 1);
    }

    function destructured() public returns (uint64) {
        Item memory item = Item(1, 2);
        (Item memory other, uint64 n) = same(item);
        other.count = 6;
        return item.count * 10 + n;
    }

    function destructured_later() public returns (uint64) {
        Item memory item = Item(1, 2);
        Item memory other = Item(3, 4);
        uint64 n = 0;
        (other, n) = same(item);
        other.price = 7;
        return item.price * 10 + n;
    }

    function in_struct_literal() public returns (uint64) {
        uint64[] memory amounts = new uint64[](1);
        Order memory order = Order(1, amounts);
        order.amounts[0] = 8;
        return amounts[0];
    }

    function in_struct_member() public returns (uint64) {
        uint64[] memory amounts = new uint64[](1);
        Order memory order = Order(1, new uint64[](3));
        order.amounts = amounts;
        order.amounts[0] = 9;
        return amounts[0];
    }

    function in_array_element() public returns (uint64) {
        uint64[] memory row = new uint64[](1);
        uint64[][] memory rows = new uint64[][](2);
        rows[1] = row;
        rows[1][0] = 3;
        return row[0];
    }

    function not_a_reference() public returns (uint64) {
        Item memory item = Item(1, 2);
        Item memory other = Item(3, 4);
        other.count = 5;
        return item.count;
    }
}"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for (function, expected) in [
        ("assigned_later", 4),
        ("first", 40),
        ("second", 4),
        ("assigned_again", 5),
        ("destructured", 61),
        ("destructured_later", 71),
        ("in_struct_literal", 8),
        ("in_struct_member", 9),
        ("in_array_element", 3),
        ("not_a_reference", 1),
    ] {
        let res = runtime.invoke_contract(addr, function, vec![]);
        assert_eq!(u64::from_val(env, &res), expected, "{function}");
    }
}

#[test]
fn write_through_storage_reference() {
    let runtime = build_solidity(
        r#"contract C {
    struct Account {
        uint64 balance;
        uint64 nonce;
    }

    Account buyer;
    Account seller;

    function pay(bool to_buyer) internal {
        Account storage account;
        if (to_buyer) {
            account = buyer;
        } else {
            account = seller;
        }
        account.balance = 5;
    }

    function pay_buyer() public returns (uint64) {
        pay(true);
        return buyer.balance * 10 + seller.balance;
    }

    function pay_seller() public returns (uint64) {
        pay(false);
        return seller.balance;
    }

    function find() internal returns (Account storage, uint64) {
        return (seller, 1);
    }

    function destructured() public returns (uint64) {
        (Account storage account, uint64 n) = find();
        account.nonce = 7;
        return seller.nonce * 10 + n;
    }
}"#,
        |_| {},
    );
    let env = &runtime.env;
    let addr = runtime.contracts.last().unwrap();

    for (function, expected) in [("pay_seller", 5), ("pay_buyer", 55), ("destructured", 71)] {
        let res = runtime.invoke_contract(addr, function, vec![]);
        assert_eq!(u64::from_val(env, &res), expected, "{function}");
    }
}
