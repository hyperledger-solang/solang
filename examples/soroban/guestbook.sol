/// SPDX-License-Identifier: Apache-2.0

contract guestbook {
    mapping(address => string) public persistent messages;
    mapping(address => bool) public persistent signed;
    uint public instance total_signatures;

    event Signed(address indexed signer, string message);
    event Removed(address indexed signer);

    function sign(address signer, string memory message) public {
        signer.requireAuth();
        require(bytes(message).length > 0, "empty message");

        if (!signed[signer]) {
            signed[signer] = true;
            total_signatures += 1;
        }
        messages[signer] = message;
        emit Signed(signer, message);
    }

    function get_message(address signer) public view returns (string memory) {
        require(signed[signer], "not signed");
        return messages[signer];
    }

    function remove(address signer) public {
        signer.requireAuth();
        require(signed[signer], "not signed");

        delete messages[signer];
        delete signed[signer];
        total_signatures -= 1;
        emit Removed(signer);
    }
}
