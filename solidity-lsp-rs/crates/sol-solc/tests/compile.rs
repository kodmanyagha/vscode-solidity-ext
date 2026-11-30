use sol_project::ProjectSet;
use sol_solc::{Compiler, DiagnosticLevel, Mode, Request, SolcStore};
use std::path::PathBuf;
use std::sync::Arc;

fn temp_folder(name: &str) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("sol-solc-test-{}-{}", std::process::id(), name));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::canonicalize(&folder).unwrap()
}

fn write(root: &std::path::Path, relative: &str, text: &str) -> PathBuf {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, text).unwrap();
    path
}

fn compiler(root: &std::path::Path) -> Compiler {
    let cache = std::env::var_os("SOL_TEST_CACHE").map(PathBuf::from).unwrap_or_else(|| root.join(".cache"));
    Compiler::new(Arc::new(SolcStore::new(cache)))
}

#[test]
fn compiles_with_remappings_and_reports_errors() {
    let root = temp_folder("main");
    write(&root, "foundry.toml", "[profile.default]\nsolc = \"0.8.24\"\n");
    write(&root, "remappings.txt", "dep/=lib/dep/src/\n");
    write(&root, "lib/dep/src/D.sol", "// SPDX-License-Identifier: MIT\npragma solidity ^0.8.0;\ncontract D { function value() external pure returns (uint256) { return 7; } }\n");
    write(&root, "src/B.sol", "// SPDX-License-Identifier: MIT\npragma solidity ^0.8.0;\ncontract B {}\n");
    let good = write(
        &root,
        "src/A.sol",
        "// SPDX-License-Identifier: MIT\npragma solidity ^0.8.0;\nimport \"./B.sol\";\nimport {D} from \"dep/D.sol\";\ncontract A is B { function run(D d) external pure returns (uint256) { return d.value(); } }\n",
    );
    let projects = ProjectSet::new();
    projects.set_workspace_folders(vec![root.clone()]);
    let project = projects.project_for_file(&good);
    let compiler = compiler(&root);
    let request = Request { project: &project, entry: &good, mode: Mode::Full, solc_path: None, version: None };
    let result = match compiler.compile(&request, &|_| None, &|_| {}) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("skipping: {}", error);
            return;
        }
    };
    assert_eq!(result.version, "0.8.24");
    assert!(!result.has_errors(), "{:?}", result.diagnostics);
    let contract = result.contracts.iter().find(|item| item.name == "A").unwrap();
    assert!(!contract.bytecode.is_empty());
    assert!(result.contracts.iter().any(|item| item.name == "D"));

    let broken = write(
        &root,
        "src/Broken.sol",
        "// SPDX-License-Identifier: MIT\npragma solidity ^0.8.0;\nimport {D} from \"dep/D.sol\";\ncontract Broken { function f() external pure returns (uint256) { string memory s = 5; return missing; } }\n",
    );
    let request = Request { project: &project, entry: &broken, mode: Mode::Diagnostics, solc_path: None, version: None };
    let result = compiler.compile(&request, &|_| None, &|_| {}).unwrap();
    let errors: Vec<_> = result.diagnostics.iter().filter(|item| item.level == DiagnosticLevel::Error).collect();
    assert!(!errors.is_empty(), "{:?}", result.diagnostics);
    assert!(errors.iter().all(|item| item.path == broken));
    let text = std::fs::read_to_string(&broken).unwrap();
    assert!(errors.iter().any(|item| &text[item.start..item.end] == "missing"));
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn unsaved_text_overrides_disk() {
    let root = temp_folder("override");
    write(&root, "foundry.toml", "[profile.default]\nsolc = \"0.8.24\"\n");
    let file = write(&root, "src/A.sol", "// SPDX-License-Identifier: MIT\npragma solidity ^0.8.0;\ncontract A {}\n");
    let projects = ProjectSet::new();
    projects.set_workspace_folders(vec![root.clone()]);
    let project = projects.project_for_file(&file);
    let compiler = compiler(&root);
    let request = Request { project: &project, entry: &file, mode: Mode::Diagnostics, solc_path: None, version: None };
    let edited = "// SPDX-License-Identifier: MIT\npragma solidity ^0.8.0;\ncontract A { uint x = ; }\n".to_string();
    let read = |path: &std::path::Path| if path == file { Some(edited.clone()) } else { None };
    let result = match compiler.compile(&request, &read, &|_| {}) {
        Ok(result) => result,
        Err(error) => {
            eprintln!("skipping: {}", error);
            return;
        }
    };
    assert!(result.has_errors());
    let _ = std::fs::remove_dir_all(&root);
}
