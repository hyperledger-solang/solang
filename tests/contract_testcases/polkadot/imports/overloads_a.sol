function size(uint32 value) pure returns (uint32) {
    return value;
}

event Sent(uint32 amount);

// ---- Expect: diagnostics ----
// warning: 5:7-11: event 'Sent' has never been emitted
