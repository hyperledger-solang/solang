contract C {
    function f1(address a) public {
        a.call{value: 1, gas: 2}("");
    }

    function f2(address a) public {
        a.call{value: 1, gas: 2}("");
    }

    function f3(address a) public {
        a.call{value: 1, gas: 2}("");
    }

    function f4(address a) public {
        a.call{value: 1, gas: 2}("");
    }

    function f5(address a) public {
        a.call{value: 1, gas: 2}("");
    }

    function f6(address a) public {
        a.call{value: 1, gas: 2}("");
    }

    function f7(address a) public {
        a.call{value: 1, gas: 2}("");
    }

    function f8(address a) public {
        a.call{value: 1, gas: 2}("");
    }

    function gas_first(address a) public {
        a.call{gas: 2, value: 1}("");
    }
}
// ---- Expect: diagnostics ----
// error: 3:16-24: Solana Cross Program Invocation (CPI) cannot transfer native value. See https://solang.readthedocs.io/en/latest/language/functions.html#value_transfer
// error: 3:26-32: 'gas' not permitted for external calls or constructors on Solana
// error: 7:16-24: Solana Cross Program Invocation (CPI) cannot transfer native value. See https://solang.readthedocs.io/en/latest/language/functions.html#value_transfer
// error: 7:26-32: 'gas' not permitted for external calls or constructors on Solana
// error: 11:16-24: Solana Cross Program Invocation (CPI) cannot transfer native value. See https://solang.readthedocs.io/en/latest/language/functions.html#value_transfer
// error: 11:26-32: 'gas' not permitted for external calls or constructors on Solana
// error: 15:16-24: Solana Cross Program Invocation (CPI) cannot transfer native value. See https://solang.readthedocs.io/en/latest/language/functions.html#value_transfer
// error: 15:26-32: 'gas' not permitted for external calls or constructors on Solana
// error: 19:16-24: Solana Cross Program Invocation (CPI) cannot transfer native value. See https://solang.readthedocs.io/en/latest/language/functions.html#value_transfer
// error: 19:26-32: 'gas' not permitted for external calls or constructors on Solana
// error: 23:16-24: Solana Cross Program Invocation (CPI) cannot transfer native value. See https://solang.readthedocs.io/en/latest/language/functions.html#value_transfer
// error: 23:26-32: 'gas' not permitted for external calls or constructors on Solana
// error: 27:16-24: Solana Cross Program Invocation (CPI) cannot transfer native value. See https://solang.readthedocs.io/en/latest/language/functions.html#value_transfer
// error: 27:26-32: 'gas' not permitted for external calls or constructors on Solana
// error: 31:16-24: Solana Cross Program Invocation (CPI) cannot transfer native value. See https://solang.readthedocs.io/en/latest/language/functions.html#value_transfer
// error: 31:26-32: 'gas' not permitted for external calls or constructors on Solana
// error: 35:16-22: 'gas' not permitted for external calls or constructors on Solana
