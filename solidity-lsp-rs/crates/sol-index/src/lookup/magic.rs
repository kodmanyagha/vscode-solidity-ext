use crate::model::Ty;

pub const MAGIC_GLOBALS: [(&str, &str); 4] = [
    ("msg", "message data"),
    ("block", "block data"),
    ("tx", "transaction data"),
    ("abi", "encoding functions"),
];

pub const GLOBAL_FUNCTIONS: [(&str, &str, &str); 17] = [
    ("require", "require(bool condition, string memory message)", "Reverts when the condition is false"),
    ("assert", "assert(bool condition)", "Panics when the condition is false"),
    ("revert", "revert(string memory reason)", "Reverts execution"),
    ("keccak256", "keccak256(bytes memory data) returns (bytes32)", "Keccak-256 hash"),
    ("sha256", "sha256(bytes memory data) returns (bytes32)", "SHA-256 hash"),
    ("ripemd160", "ripemd160(bytes memory data) returns (bytes20)", "RIPEMD-160 hash"),
    ("ecrecover", "ecrecover(bytes32 hash, uint8 v, bytes32 r, bytes32 s) returns (address)", "Recover signer address"),
    ("addmod", "addmod(uint x, uint y, uint k) returns (uint)", "(x + y) % k"),
    ("mulmod", "mulmod(uint x, uint y, uint k) returns (uint)", "(x * y) % k"),
    ("gasleft", "gasleft() returns (uint256)", "Remaining gas"),
    ("blockhash", "blockhash(uint blockNumber) returns (bytes32)", "Hash of a recent block"),
    ("selfdestruct", "selfdestruct(address payable recipient)", "Destroy the contract"),
    ("blobhash", "blobhash(uint index) returns (bytes32)", "Versioned hash of a blob"),
    ("payable", "payable(address)", "Convert to address payable"),
    ("type", "type(T)", "Type information"),
    ("this", "this", "Current contract"),
    ("super", "super", "Parent contract"),
];

fn table(items: &[(&str, &str)]) -> Vec<(String, Ty)> {
    items.iter().map(|(name, ty)| (name.to_string(), Ty::basic(ty))).collect()
}

pub fn magic_members(magic: &str) -> Vec<(String, Ty)> {
    match magic {
        "msg" => table(&[("sender", "address"), ("value", "uint256"), ("data", "bytes"), ("sig", "bytes4"), ("gas", "uint256")]),
        "block" => table(&[
            ("timestamp", "uint256"),
            ("number", "uint256"),
            ("chainid", "uint256"),
            ("coinbase", "address"),
            ("difficulty", "uint256"),
            ("prevrandao", "uint256"),
            ("gaslimit", "uint256"),
            ("basefee", "uint256"),
            ("blobbasefee", "uint256"),
        ]),
        "tx" => table(&[("origin", "address"), ("gasprice", "uint256")]),
        "abi" => ["encode", "encodePacked", "encodeWithSelector", "encodeWithSignature", "encodeCall", "decode"]
            .iter()
            .map(|name| (name.to_string(), Ty::Magic(if *name == "decode" { "abi_decode" } else { "abi_encode" })))
            .collect(),
        _ => Vec::new(),
    }
}

pub fn basic_members(basic: &str) -> Vec<(String, Ty)> {
    let mut items = Vec::new();
    if basic == "address" {
        items.extend(table(&[("balance", "uint256"), ("code", "bytes"), ("codehash", "bytes32")]));
        for name in ["call", "delegatecall", "staticcall", "send", "transfer"] {
            items.push((name.to_string(), Ty::Magic("address_call")));
        }
    }
    if basic == "bytes" || basic == "string" {
        items.push(("length".to_string(), Ty::basic("uint256")));
        items.push(("concat".to_string(), Ty::Magic("concat")));
    }
    if basic == "bytes" {
        items.push(("push".to_string(), Ty::Magic("push")));
        items.push(("pop".to_string(), Ty::Magic("pop")));
    }
    items
}

pub fn array_members() -> Vec<(String, Ty)> {
    vec![
        ("length".to_string(), Ty::basic("uint256")),
        ("push".to_string(), Ty::Magic("push")),
        ("pop".to_string(), Ty::Magic("pop")),
    ]
}

pub fn function_members() -> Vec<(String, Ty)> {
    vec![
        ("selector".to_string(), Ty::basic("bytes4")),
        ("address".to_string(), Ty::basic("address")),
    ]
}

pub fn type_info_members(is_integer: bool) -> Vec<(String, Ty)> {
    if is_integer {
        return vec![("max".to_string(), Ty::Unknown), ("min".to_string(), Ty::Unknown)];
    }
    vec![
        ("name".to_string(), Ty::basic("string")),
        ("creationCode".to_string(), Ty::basic("bytes")),
        ("runtimeCode".to_string(), Ty::basic("bytes")),
        ("interfaceId".to_string(), Ty::basic("bytes4")),
    ]
}

pub fn global_function_result(name: &str) -> Ty {
    match name {
        "keccak256" | "sha256" | "blockhash" | "blobhash" => Ty::basic("bytes32"),
        "ripemd160" => Ty::basic("bytes20"),
        "ecrecover" => Ty::basic("address"),
        "addmod" | "mulmod" | "gasleft" => Ty::basic("uint256"),
        "payable" => Ty::basic("address"),
        "abi_encode" => Ty::basic("bytes"),
        "address_call" | "concat" => Ty::basic("bytes"),
        _ => Ty::Unknown,
    }
}
