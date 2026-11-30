use sol_solc::versions::{Requirement, Version};

fn matches(requirement: &str, version: &str) -> bool {
    Requirement::parse(requirement).unwrap().matches(&Version::parse(version).unwrap())
}

#[test]
fn caret_follows_solidity_rules() {
    assert!(matches("^0.8.0", "0.8.28"));
    assert!(!matches("^0.8.0", "0.9.0"));
    assert!(!matches("^0.8.20", "0.8.19"));
    assert!(matches("^1.2.3", "1.9.0"));
}

#[test]
fn ranges_and_alternatives() {
    assert!(matches(">=0.6.0 <0.9.0", "0.8.4"));
    assert!(!matches(">=0.6.0 <0.9.0", "0.9.0"));
    assert!(matches("^0.7.0 || ^0.8.0", "0.8.1"));
    assert!(matches("0.8.x", "0.8.17"));
    assert!(matches(">= 0.4.22 < 0.9.0", "0.5.0"));
    assert!(matches("=0.8.1", "0.8.1"));
    assert!(!matches("0.8.1", "0.8.2"));
    assert!(matches("~0.8.2", "0.8.9"));
}

#[test]
fn flatten_joins_imports_once() {
    let root = std::env::temp_dir().join(format!("sol-flatten-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("foundry.toml"), "[profile.default]\n").unwrap();
    std::fs::write(root.join("src/A.sol"), "// SPDX-License-Identifier: MIT\npragma solidity ^0.8.0;\ncontract A {}\n").unwrap();
    std::fs::write(root.join("src/B.sol"), "// SPDX-License-Identifier: MIT\npragma solidity ^0.8.0;\nimport \"./A.sol\";\ncontract B is A {}\n").unwrap();
    let main = root.join("src/Main.sol");
    std::fs::write(&main, "// SPDX-License-Identifier: MIT\npragma solidity ^0.8.0;\nimport \"./A.sol\";\nimport \"./B.sol\";\ncontract Main is B {}\n").unwrap();
    let projects = sol_project::ProjectSet::new();
    projects.set_workspace_folders(vec![root.clone()]);
    let project = projects.project_for_file(&main);
    let text = sol_solc::flatten::flatten(&project, &main, &|_| None).unwrap();
    assert_eq!(text.matches("contract A {}").count(), 1);
    assert!(text.find("contract A {}").unwrap() < text.find("contract B is A").unwrap());
    assert!(!text.contains("import "));
    assert_eq!(text.matches("SPDX-License-Identifier").count(), 1);
    let _ = std::fs::remove_dir_all(&root);
}
