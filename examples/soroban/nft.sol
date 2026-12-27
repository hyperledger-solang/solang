// SPDX-License-Identifier: Apache-2.0
// A minimal ERC-721 style NFT on Soroban.
//
// Differences from the EVM version:
// - There is no msg.sender. A function that needs a signer takes the address as an argument
//   and calls requireAuth() on it, so the host checks the signature.
// - There is no zero address, so a separate `minted` mapping records which ids exist, and
//   minting emits its own Mint event instead of a Transfer from address(0).
// - Every state variable has an explicit storage type: settings live in instance storage,
//   ownership in persistent storage.
pragma solidity ^0.8.20;

contract nft {
    address instance admin;
    string public instance name;
    string public instance symbol;

    mapping(uint64 => bool) persistent minted;
    mapping(uint64 => address) persistent owners;
    mapping(address => uint64) persistent balances;

    event Mint(address indexed to, uint64 indexed id);
    event Transfer(address indexed from, address indexed to, uint64 indexed id);

    constructor(address _admin, string memory _name, string memory _symbol) {
        admin = _admin;
        name = _name;
        symbol = _symbol;
    }

    /// Create token `id` and give it to `to`. Only the admin can mint.
    function mint(address to, uint64 id) public {
        admin.requireAuth();
        require(!minted[id], "token already minted");

        minted[id] = true;
        owners[id] = to;
        balances[to] += 1;

        emit Mint(to, id);
    }

    /// Move token `id` from `from` to `to`. `from` must own it and sign the call.
    function transfer(address from, address to, uint64 id) public {
        from.requireAuth();
        require(minted[id], "token does not exist");
        address owner = owners[id];
        require(owner == from, "not the owner");

        owners[id] = to;
        balances[from] -= 1;
        balances[to] += 1;

        emit Transfer(from, to, id);
    }

    function ownerOf(uint64 id) public view returns (address) {
        require(minted[id], "token does not exist");
        return owners[id];
    }

    function balanceOf(address owner) public view returns (uint64) {
        return balances[owner];
    }

    function exists(uint64 id) public view returns (bool) {
        return minted[id];
    }
}
