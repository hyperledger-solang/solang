type Id is uint16;

enum Color { Red, Green, Blue }

contract C {
    uint8 constant A = uint8(uint16(200));
    uint8 public b = uint8((uint256(300)));
    int8 public c = int8(-int16(300));
    int64 public d = int64(uint64(0xffffffffffffffff));
    uint32 public e = uint32(bytes4(0x87654321));
    bytes32 public f = bytes4(0x12345678);
    bytes2 public g = bytes2(bytes4(0x12345678));
    bytes32 public h = bytes32(bytes4(uint32(5)));
    uint8 public i = uint8(Id.unwrap(Id.wrap(300)));
    uint8 public j = uint8(Color.Blue) + A;

    // number literals have to fit
    function literal1() public returns (uint8 a) {
        a = uint8(300);
    }

    function literal2() public returns (int8 a) {
        a = int8((200));
    }

    function literal3() public returns (int8 a) {
        a = int8(-(300));
    }

    function literal4() public returns (bytes32 a) {
        a = bytes32(0x12345678);
    }

    // implicit conversions do not truncate
    function implicit1() public returns (uint8 a) {
        a = uint16(300);
    }

    function implicit2() public returns (bytes2 a) {
        a = bytes4(0x12345678);
    }

    // the types have different lengths
    function length1() public returns (bytes4 a) {
        a = bytes4(uint16(5));
    }

    function length2() public returns (uint16 a) {
        a = uint16(bytes4(0x12345678));
    }
}

// ---- Expect: diagnostics ----
// error: 19:13-23: implicit conversion would truncate from 'uint16' to 'uint8'
// error: 23:13-24: implicit conversion would truncate from 'uint8' to 'int8'
// error: 27:13-25: implicit conversion would truncate from 'int16' to 'int8'
// error: 31:13-32: number of 4 bytes cannot be converted to type 'bytes32'
// error: 36:13-24: implicit conversion would truncate from 'uint16' to 'uint8'
// error: 40:13-31: number of 4 bytes cannot be converted to type 'bytes2'
// error: 45:13-30: number of 2 bytes cannot be converted to type 'bytes4'
// error: 49:13-39: implicit conversion would truncate from 'bytes4' to 'uint16'
