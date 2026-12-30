contract test {
            function power(int64 base, uint64 exp) public returns (int64) {
                return base ** exp;
            }
       }
// ---- Expect: diagnostics ----
// warning: 2:13-74: function can be declared 'pure'
