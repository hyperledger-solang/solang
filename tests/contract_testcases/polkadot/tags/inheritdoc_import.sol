import "./inheritdoc_base.sol" as API;
import {Base as Parent} from "./inheritdoc_base.sol";

contract Qualified is API.Base {
    /// @inheritdoc API.Base
    function f() external pure override {}
}

contract Renamed is Parent {
    /// @inheritdoc Parent
    function f() external pure override {}
}

contract Original is Parent {
    /// @inheritdoc Base
    function f() external pure override {}
}

contract Unrelated is API.Base {
    /// @inheritdoc API.Other
    function f() external pure override {}
}

contract InvalidQualifier is Parent {
    /// @inheritdoc Parent.Parent
    function f() external pure override {}
}

contract SelfReference is Parent {
    /// @inheritdoc SelfReference
    function f() external pure override {}
}

// ---- Expect: diagnostics ----
// error: 20:21-30: base contract 'API.Other' not found in tag '@inheritdoc'
// error: 25:21-34: base contract 'Parent.Parent' not found in tag '@inheritdoc'
// error: 30:21-34: base contract 'SelfReference' not found in tag '@inheritdoc'
