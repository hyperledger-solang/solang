contract Totals {
    uint128[] totals;
    int64[4] limits;

    function set(uint64[] memory values) public {
        totals = values;
    }

    function reset() public {
        int32[2] memory first = [int32(-10), 10];

        // limits[2] and limits[3] are 0 after this
        limits = first;
    }
}
