use sol_syntax::ast::*;
use sol_syntax::parse;

const SAMPLE: &str = r#"
// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;
import {IERC20 as Token, Other} from "@openzeppelin/contracts/token/ERC20/IERC20.sol";
import "./Local.sol" as Local;

/// @notice Vault
abstract contract Vault is Base, Ownable(msg.sender) {
    using SafeERC20 for IERC20;
    struct Entry { uint256 amount; address owner; }
    enum State { Open, Closed }
    event Deposited(address indexed from, uint256 amount);
    error NotAllowed(address who);
    type Price is uint256;
    mapping(address => Entry) public entries;
    uint256 public constant LIMIT = 10 ether;

    modifier onlyOpen() { require(state == State.Open); _; }

    constructor(address first) payable {}

    function deposit(uint256 amount) external payable onlyOpen returns (uint256 total) {
        Entry storage entry = entries[msg.sender];
        (bool ok, ) = payable(msg.sender).call{value: amount}("");
        for (uint256 i = 0; i < 3; i++) { entry.amount += i; }
        unchecked { total = entry.amount + amount; }
        emit Deposited(msg.sender, amount);
        if (!ok) revert NotAllowed(msg.sender);
        try this.deposit(1) returns (uint256 value) { total = value; } catch Error(string memory reason) { } catch { }
        assembly { let x := 1 }
    }

    receive() external payable {}
}

function helper(uint256 a) pure returns (uint256) { return a * 2; }
"#;

fn contract(file: &sol_syntax::SourceFile) -> &Contract {
    file.items
        .iter()
        .find_map(|item| if let Item::Contract(contract) = item { Some(contract) } else { None })
        .unwrap()
}

#[test]
fn parses_sample_without_errors() {
    let file = parse(SAMPLE);
    assert!(file.errors.is_empty(), "{:?}", file.errors);
    let vault = contract(&file);
    assert_eq!(vault.name.text, "Vault");
    assert!(vault.is_abstract);
    assert_eq!(vault.bases.len(), 2);
    assert_eq!(vault.members.len(), 12);
    assert!(vault.doc.is_some());
}

#[test]
fn reads_imports() {
    let file = parse(SAMPLE);
    let imports: Vec<&Import> = file
        .items
        .iter()
        .filter_map(|item| if let Item::Import(import) = item { Some(import) } else { None })
        .collect();
    assert_eq!(imports.len(), 2);
    assert_eq!(imports[0].path, "@openzeppelin/contracts/token/ERC20/IERC20.sol");
    match &imports[0].kind {
        ImportKind::Names(names) => assert_eq!(names[0].alias.as_ref().unwrap().text, "Token"),
        _ => panic!("names expected"),
    }
}

#[test]
fn survives_broken_code() {
    let broken = "contract A {\n function f() public {\n  uint x = msg.\n  foo(\n }\n function g() public {} \n}";
    let file = parse(broken);
    assert!(!file.errors.is_empty());
    let a = contract(&file);
    assert!(a.members.iter().any(|item| matches!(item, Item::Function(function) if function.name.as_ref().is_some_and(|name| name.text == "g"))));
}
