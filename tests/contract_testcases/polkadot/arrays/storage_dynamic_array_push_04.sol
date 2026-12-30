contract C {
    uint32[] list;

    function assigned() public view {
        list.push() = 1;
    }

    function returned() public view returns (uint32) {
        return list.push();
    }
}

// ---- Expect: diagnostics ----
// error: 5:9-13: function declared 'view' but this expression writes to state
// error: 9:21-25: function declared 'view' but this expression writes to state
