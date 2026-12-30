import "./module.sol" as Inner;

// ---- Expect: diagnostics ----
// warning: 1:1-26: global constant 'LIMIT' has never been used
// warning: 16:5-29: storage variable 'BASE' has been assigned, but never read
