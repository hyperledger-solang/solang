contract Slices {
    function sum(uint64[] calldata values) internal pure returns (uint64 total) {
        for (uint32 i = 0; i < values.length; i++) {
            total += values[i];
        }
    }

    // The sum of all elements but the first and the last
    function inner(uint64[] calldata values) public pure returns (uint64) {
        return sum(values[1:values.length - 1]);
    }

    // Split the data in the first four bytes and the rest
    function split(bytes calldata data) public pure returns (bytes4, bytes memory) {
        return (bytes4(data[:4]), data[4:]);
    }
}
