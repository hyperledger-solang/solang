// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::FromVal;

const CONTRACT: &str = r#"
    contract DeleteStorage {
        uint64 public instance x = 42;
        uint64 public temporary y = 99;
        uint64 public persistent z = 77;
        uint64 public unannotated = 55;
        bool public instance flag = true;

        function clear() public {
            delete x;
            delete y;
            delete z;
            delete unannotated;
            delete flag;
        }

        function set_after_delete() public {
            x = 100;
            y = 200;
            z = 300;
        }

        function get_x() public view returns (uint64) { return x; }
        function get_y() public view returns (uint64) { return y; }
        function get_z() public view returns (uint64) { return z; }
        function get_unannotated() public view returns (uint64) { return unannotated; }
        function get_flag() public view returns (bool) { return flag; }
    }
"#;

#[test]
fn delete_clears_instance_temporary_and_persistent_storage() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let get_u64 = |name| u64::from_val(env, &runtime.invoke_contract(addr, name, vec![]));
    let get_bool = |name| bool::from_val(env, &runtime.invoke_contract(addr, name, vec![]));

    assert_eq!(get_u64("get_x"), 42);
    assert_eq!(get_u64("get_y"), 99);
    assert_eq!(get_u64("get_z"), 77);
    assert_eq!(get_u64("get_unannotated"), 55);
    assert!(get_bool("get_flag"));

    runtime.invoke_contract(addr, "clear", vec![]);

    assert_eq!(get_u64("get_x"), 0);
    assert_eq!(get_u64("get_y"), 0);
    assert_eq!(get_u64("get_z"), 0);
    assert_eq!(get_u64("get_unannotated"), 0);
    assert!(!get_bool("get_flag"));

    runtime.invoke_contract(addr, "set_after_delete", vec![]);

    assert_eq!(get_u64("get_x"), 100);
    assert_eq!(get_u64("get_y"), 200);
    assert_eq!(get_u64("get_z"), 300);
}
