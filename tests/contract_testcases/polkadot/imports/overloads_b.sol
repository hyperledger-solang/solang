function size(bool value) pure returns (uint32) {
    return value ? 1 : 0;
}

function count(uint32 value) pure returns (uint32) {
    return value;
}

event Sent(uint32 amount, bool done);

// ---- Expect: diagnostics ----
// warning: 9:7-11: event 'Sent' has never been emitted
