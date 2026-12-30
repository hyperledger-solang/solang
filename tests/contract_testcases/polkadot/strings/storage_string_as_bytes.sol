contract C {
    string text;

    function change() public view {
        bytes(text)[0] = 0x41;
    }

    function push() public view {
        bytes(text).push(0x41);
    }

    function pop() public pure {
        bytes(text).pop();
    }

    // This changes a copy in memory
    function copy() public view returns (uint32) {
        bytes memory data = bytes(text);
        data[0] = 0x41;
        return data.length;
    }

    function length() public view returns (uint32) {
        return bytes(text).length;
    }
}

// ---- Expect: diagnostics ----
// error: 5:15-19: function declared 'view' but this expression writes to state
// error: 9:9-31: function declared 'view' but this expression writes to state
// error: 13:9-20: function declared 'pure' but this expression reads from state
// error: 13:9-26: function declared 'pure' but this expression writes to state
// error: 13:15-19: function declared 'pure' but this expression reads from state
