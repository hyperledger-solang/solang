// SPDX-License-Identifier: Apache-2.0

use crate::build_solidity;
use soroban_sdk::{Bytes, BytesN, FromVal, IntoVal};

const CONTRACT: &str = r#"
    contract BytesStorageTypes {
        bytes public instance inst_data;
        bytes public temporary temp_data;
        bytes public persistent pers_data;
        bytes public default_data;

        function init() public {
            inst_data = hex"aabbcc";
            temp_data = hex"112233";
            pers_data = hex"ddeeff";
            default_data = hex"445566";
        }

        function read_inst(uint32 i) public view returns (bytes1) { return inst_data[i]; }
        function read_temp(uint32 i) public view returns (bytes1) { return temp_data[i]; }
        function read_pers(uint32 i) public view returns (bytes1) { return pers_data[i]; }
        function read_default(uint32 i) public view returns (bytes1) { return default_data[i]; }

        function write_inst(uint32 i, bytes1 v) public { inst_data[i] = v; }
        function write_temp(uint32 i, bytes1 v) public { temp_data[i] = v; }
        function write_pers(uint32 i, bytes1 v) public { pers_data[i] = v; }
        function write_default(uint32 i, bytes1 v) public { default_data[i] = v; }

        function or_inst(uint32 i, bytes1 mask) public { inst_data[i] |= mask; }
        function or_temp(uint32 i, bytes1 mask) public { temp_data[i] |= mask; }

        function all_inst() public view returns (bytes memory) { return inst_data; }
        function all_temp() public view returns (bytes memory) { return temp_data; }
        function all_pers() public view returns (bytes memory) { return pers_data; }
        function all_default() public view returns (bytes memory) { return default_data; }
    }
"#;

#[test]
fn bytes_subscript_read_and_write_respects_storage_type() {
    let runtime = build_solidity(CONTRACT, |_| {});
    let addr = runtime.contracts.last().unwrap();
    let env = &runtime.env;

    let read_byte = |fn_name: &str, idx: u32| -> BytesN<1> {
        let res = runtime.invoke_contract(addr, fn_name, vec![idx.into_val(env)]);
        BytesN::<1>::from_val(env, &res)
    };
    let byte = |b: u8| BytesN::from_array(env, &[b]);
    let write_byte = |fn_name: &str, idx: u32, b: u8| {
        let args = vec![idx.into_val(env), byte(b).into_val(env)];
        runtime.invoke_contract(addr, fn_name, args);
    };
    let read_all = |fn_name: &str| -> Bytes {
        let res = runtime.invoke_contract(addr, fn_name, vec![]);
        Bytes::from_val(env, &res)
    };
    let expect = |slice: &[u8]| Bytes::from_slice(env, slice);

    runtime.invoke_contract(addr, "init", vec![]);

    // Reads must hit each variable's own storage type (instance/temporary/persistent/default)
    assert_eq!(read_byte("read_inst", 0), byte(0xaa));
    assert_eq!(read_byte("read_inst", 2), byte(0xcc));
    assert_eq!(read_byte("read_temp", 0), byte(0x11));
    assert_eq!(read_byte("read_temp", 2), byte(0x33));
    assert_eq!(read_byte("read_pers", 0), byte(0xdd));
    assert_eq!(read_byte("read_default", 0), byte(0x44));

    // Writes must mutate the right storage type without touching persistent storage
    write_byte("write_inst", 1, 0x99);
    write_byte("write_temp", 1, 0x88);
    write_byte("write_pers", 1, 0x77);
    write_byte("write_default", 1, 0x66);

    assert_eq!(read_byte("read_inst", 1), byte(0x99));
    assert_eq!(read_byte("read_temp", 1), byte(0x88));
    assert_eq!(read_byte("read_pers", 1), byte(0x77));
    assert_eq!(read_byte("read_default", 1), byte(0x66));

    // Compound read-modify-write (|=) on instance and temporary bytes
    write_byte("or_inst", 0, 0x05);
    write_byte("or_temp", 2, 0x0c);

    assert_eq!(read_all("all_inst"), expect(&[0xaf, 0x99, 0xcc]));
    assert_eq!(read_all("all_temp"), expect(&[0x11, 0x88, 0x3f]));
    assert_eq!(read_all("all_pers"), expect(&[0xdd, 0x77, 0xff]));
    assert_eq!(read_all("all_default"), expect(&[0x44, 0x66, 0x66]));
}
