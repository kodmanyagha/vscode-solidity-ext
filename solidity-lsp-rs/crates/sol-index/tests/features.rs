mod support;

use sol_index::queries::CompletionKind;
use support::Workspace;

const TOKEN: &str = r#"// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;

interface IToken {
    event Transfer(address indexed from, address indexed to, uint256 value);
    /// @notice Moves tokens
    /// @param to receiver
    function transfer(address to, uint256 amount) external returns (bool);
    function balanceOf(address owner) external view returns (uint256);
}

library MathLib {
    function double(uint256 value) internal pure returns (uint256) { return value * 2; }
}

contract Base {
    uint256 public total;
    function baseHelper() internal view returns (uint256) { return total; }
}
"#;

fn setup(workspace: &Workspace) {
    workspace.write("foundry.toml", "[profile.default]\nsrc = \"src\"\n");
    workspace.write("src/Token.sol", TOKEN);
}

#[test]
fn goes_to_definition_through_imports_inheritance_and_using() {
    let workspace = Workspace::new();
    setup(&workspace);
    let source = r#"import {IToken, MathLib, Base} from "./Token.sol";
contract Vault is Base {
    using MathLib for uint256;
    IToken public token;
    function run(uint256 amount) external returns (uint256) {
        token.transfer(msg.sender, amount);
        uint256 doubled = amount.dou|ble();
        return baseHelper() + doubled;
    }
}
"#;
    let (path, offset) = workspace.open("src/Vault.sol", source);
    let found = workspace.index.definition(&path, offset);
    assert_eq!(found.len(), 1);
    assert!(found[0].path.ends_with("Token.sol"));
    let token = std::fs::read_to_string(&found[0].path).unwrap();
    assert_eq!(found[0].span.text(&token), "double");
    let text = std::fs::read_to_string(&path).unwrap();
    let transfer_at = text.find("transfer").unwrap() + 2;
    let transfer = workspace.index.definition(&path, transfer_at);
    assert_eq!(transfer[0].span.text(&token), "transfer");
    let helper_at = text.find("baseHelper").unwrap() + 2;
    let helper = workspace.index.definition(&path, helper_at);
    assert_eq!(helper[0].span.text(&token), "baseHelper");
    let import_at = text.find("./Token.sol").unwrap() + 3;
    let import = workspace.index.definition(&path, import_at);
    assert!(import[0].path.ends_with("Token.sol"));
}

#[test]
fn finds_references_and_renames_locals_and_members() {
    let workspace = Workspace::new();
    setup(&workspace);
    let first = r#"import {Base} from "./Token.sol";
contract One is Base { function a() external view returns (uint256) { return tot|al; } }
"#;
    let (path, offset) = workspace.open("src/One.sol", first);
    workspace.open("src/Two.sol", "import {Base} from \"./Token.sol\";\ncontract Two is Base { function b() external { total = 5; } }\n|");
    let references = workspace.index.references(&path, offset, true);
    assert_eq!(references.len(), 4);
    let edits = workspace.index.rename(&path, offset, "supply").unwrap();
    assert_eq!(edits.len(), 4);
    assert!(workspace.index.rename(&path, offset, "1bad").is_err());
}

#[test]
fn hover_shows_selector_and_natspec() {
    let workspace = Workspace::new();
    setup(&workspace);
    let (path, offset) = workspace.open("src/Use.sol", "import {IToken} from \"./Token.sol\";\ncontract U { IToken t; function f() external { t.trans|fer(address(0), 1); } }\n");
    let hover = workspace.index.hover(&path, offset).unwrap();
    assert!(hover.markdown.contains("0xa9059cbb"), "{}", hover.markdown);
    assert!(hover.markdown.contains("Moves tokens"));
}

#[test]
fn completes_members_locals_and_keywords() {
    let workspace = Workspace::new();
    setup(&workspace);
    let (path, offset) = workspace.open(
        "src/Complete.sol",
        "import {IToken, MathLib} from \"./Token.sol\";\ncontract C {\n using MathLib for uint256;\n IToken token;\n function f(uint256 amount) external {\n  token.|\n }\n}\n",
    );
    let labels: Vec<String> = workspace.index.complete(&path, offset).into_iter().map(|item| item.label).collect();
    assert!(labels.contains(&"transfer".to_string()) && labels.contains(&"balanceOf".to_string()), "{:?}", labels);
    let (path, offset) = workspace.open(
        "src/Complete2.sol",
        "import {MathLib} from \"./Token.sol\";\ncontract C {\n using MathLib for uint256;\n function f(uint256 amount) external {\n  amount.|\n }\n}\n",
    );
    let labels: Vec<String> = workspace.index.complete(&path, offset).into_iter().map(|item| item.label).collect();
    assert!(labels.contains(&"double".to_string()), "{:?}", labels);
    let (path, offset) = workspace.open("src/Complete3.sol", "contract C {\n function f(uint256 amount) external {\n  msg.|\n }\n}\n");
    let labels: Vec<String> = workspace.index.complete(&path, offset).into_iter().map(|item| item.label).collect();
    assert!(labels.contains(&"sender".to_string()) && labels.contains(&"value".to_string()));
    let (path, offset) = workspace.open("src/Complete4.sol", "contract C {\n function f(uint256 amount) external {\n  am|\n }\n}\n");
    let items = workspace.index.complete(&path, offset);
    assert!(items.iter().any(|item| item.label == "amount" && item.kind == CompletionKind::Variable));
    assert!(items.iter().any(|item| item.label == "require"));
}

#[test]
fn completes_import_paths_and_auto_imports() {
    let workspace = Workspace::new();
    setup(&workspace);
    workspace.index.index_folder(&workspace.root);
    let (path, offset) = workspace.open("src/ImportMe.sol", "import \"./|\";\n");
    let items = workspace.index.complete(&path, offset);
    assert!(items.iter().any(|item| item.label == "Token.sol"));
    let (path, offset) = workspace.open("src/Auto.sol", "contract C {\n function f() external {\n  MathL|\n }\n}\n");
    let items = workspace.index.complete(&path, offset);
    let auto = items.iter().find(|item| item.label == "MathLib").expect("auto import item");
    assert!(auto.extra_edits[0].1.contains("import {MathLib} from \"./Token.sol\""), "{:?}", auto.extra_edits);
}

#[test]
fn signature_help_and_inlay_hints() {
    let workspace = Workspace::new();
    setup(&workspace);
    let (path, offset) = workspace.open(
        "src/Sig.sol",
        "import {IToken} from \"./Token.sol\";\ncontract S { IToken t; function f() external { t.transfer(address(0), |); } }\n",
    );
    let help = workspace.index.signature_help(&path, offset).unwrap();
    assert!(help.label.starts_with("transfer(address to, uint256 amount)"), "{}", help.label);
    assert_eq!(help.active, 1);
    let hints = workspace.index.inlay_hints(&path, 0, 10_000);
    assert!(hints.iter().any(|hint| hint.label == "to:"));
}

#[test]
fn inspections_report_unresolved_imports_and_unused() {
    let workspace = Workspace::new();
    setup(&workspace);
    let (path, _) = workspace.open(
        "src/Check.sol",
        "import \"@openzeppelin/contracts/Missing.sol\";\ncontract C { function f() external { uint256 unused = 1; } }\n|",
    );
    let found = workspace.index.inspections(&path);
    assert!(found.iter().any(|item| item.code == "unresolved-import" && item.message.contains("forge install")));
    assert!(found.iter().any(|item| item.code == "unused-variable"));
    assert!(found.iter().any(|item| item.code == "missing-spdx"));
}

#[test]
fn document_and_workspace_symbols() {
    let workspace = Workspace::new();
    setup(&workspace);
    workspace.index.index_folder(&workspace.root);
    let path = workspace.root.join("src/Token.sol");
    let symbols = workspace.index.document_symbols(&path);
    assert_eq!(symbols.len(), 3);
    assert_eq!(symbols[0].children.len(), 3);
    assert!(!workspace.index.workspace_symbols("mathl").is_empty());
}

#[test]
fn audit_finds_common_problems() {
    let workspace = Workspace::new();
    setup(&workspace);
    let source = r#"// SPDX-License-Identifier: MIT
pragma solidity ^0.8.20;
interface IERC20 { function transfer(address to, uint256 amount) external returns (bool); }
contract Bank {
    mapping(address => uint256) public balances;
    uint256[] public items;
    uint256 private hidden;
    IERC20 token;
    function withdraw(uint256 amount) public {
        require(tx.origin == msg.sender);
        (bool ok, ) = msg.sender.call{value: amount}("");
        balances[msg.sender] -= amount;
        msg.sender.call{value: 1}("");
        token.transfer(msg.sender, amount);
        for (uint256 i = 0; i < items.length; i++) {}
        if (block.timestamp > 5) {}
    }
    function kill() external { selfdestruct(payable(msg.sender)); }
    function shadow(uint256 hidden) external {}
}
"#;
    let (path, _) = workspace.open("src/Bank.sol", &format!("{}|", source));
    let findings = workspace.index.audit(&path);
    let ids: Vec<&str> = findings.iter().map(|item| item.id).collect();
    for wanted in ["tx-origin", "reentrancy", "unchecked-call", "unchecked-transfer", "loop-length", "timestamp", "selfdestruct", "public-to-external", "unused-state", "shadowing", "floating-pragma"] {
        assert!(ids.contains(&wanted), "missing {} in {:?}", wanted, ids);
    }
}
