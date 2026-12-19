/// SPDX-License-Identifier: Apache-2.0

contract registry {
    mapping(string => address) public temporary owners;
    mapping(string => bool) public temporary registered;

    event Registered(address indexed owner, string name);
    event Updated(address indexed owner, string name);
    event Removed(address indexed owner, string name);

    function register(string memory name, address owner) public {
        owner.requireAuth();
        require(!registered[name], "name taken");
        owners[name] = owner;
        registered[name] = true;
        emit Registered(owner, name);
    }

    function resolve(string memory name) public view returns (address) {
        require(registered[name], "not registered");
        return owners[name];
    }

    function update(string memory name, address new_owner) public {
        require(registered[name], "not registered");
        owners[name].requireAuth();
        owners[name] = new_owner;
        emit Updated(new_owner, name);
    }

    function remove(string memory name) public {
        require(registered[name], "not registered");
        address owner = owners[name];
        owner.requireAuth();
        delete owners[name];
        delete registered[name];
        emit Removed(owner, name);
    }
}
