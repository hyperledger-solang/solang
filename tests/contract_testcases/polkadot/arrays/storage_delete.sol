
contract foo {
            int32[] bar;

            function test() public {
                delete 102;
            }
        }
// ---- Expect: diagnostics ----
// error: 6:17-27: 'delete' is only supported on storage variables and on local variables of value type
