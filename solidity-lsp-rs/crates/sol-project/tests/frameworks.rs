mod support;

use sol_project::resolver::resolve_import;
use sol_project::{Framework, ProjectSet};
use support::{same, Tree};

const TOKEN: &str = "// token\ncontract Token {}\n";

#[test]
fn foundry_project_resolves_libraries_and_remappings() {
    let tree = Tree::new();
    tree.write("foundry.toml", "[profile.default]\nsrc = \"src\"\nlibs = [\"lib\"]\nsolc = \"0.8.24\"\noptimizer = true\noptimizer_runs = 999\n");
    tree.write("remappings.txt", "@openzeppelin/=lib/openzeppelin-contracts/\n");
    let forge_test = tree.write("lib/forge-std/src/Test.sol", TOKEN);
    let erc20 = tree.write("lib/openzeppelin-contracts/contracts/token/ERC20/ERC20.sol", TOKEN);
    let main = tree.write("src/Main.sol", "");
    let local = tree.write("src/Local.sol", TOKEN);
    let set = ProjectSet::new();
    set.set_workspace_folders(vec![tree.root.clone()]);
    let project = set.project_for_file(&main);
    assert_eq!(project.frameworks, vec![Framework::Foundry]);
    assert_eq!(project.settings.versions, vec!["0.8.24".to_string()]);
    assert_eq!(project.settings.optimizer_runs, Some(999));
    assert!(same(resolve_import(&project, &main, "forge-std/Test.sol"), &forge_test));
    assert!(same(
        resolve_import(&project, &main, "@openzeppelin/contracts/token/ERC20/ERC20.sol"),
        &erc20
    ));
    assert!(same(resolve_import(&project, &main, "./Local.sol"), &local));
    assert!(same(resolve_import(&project, &main, "src/Local.sol"), &local));
}

#[test]
fn hardhat_two_reads_settings_and_node_modules() {
    let tree = Tree::new();
    tree.write("package.json", "{\"devDependencies\":{\"hardhat\":\"^2.22.0\"}}");
    tree.write(
        "hardhat.config.ts",
        "// comment\nexport default {\n  solidity: { version: \"0.8.20\", settings: { optimizer: { enabled: true, runs: 200 }, viaIR: true, evmVersion: \"paris\" } },\n  paths: { sources: \"./src-contracts\" },\n};\n",
    );
    let erc20 = tree.write("node_modules/@openzeppelin/contracts/token/ERC20/ERC20.sol", TOKEN);
    let main = tree.write("src-contracts/Main.sol", "");
    let set = ProjectSet::new();
    set.set_workspace_folders(vec![tree.root.clone()]);
    let project = set.project_for_file(&main);
    assert_eq!(project.frameworks, vec![Framework::HardhatTwo]);
    assert_eq!(project.settings.versions, vec!["0.8.20".to_string()]);
    assert_eq!(project.settings.optimizer_enabled, Some(true));
    assert_eq!(project.settings.via_ir, Some(true));
    assert_eq!(project.settings.evm_version.as_deref(), Some("paris"));
    assert!(project.source_folders.contains(&tree.path("src-contracts")));
    assert!(same(
        resolve_import(&project, &main, "@openzeppelin/contracts/token/ERC20/ERC20.sol"),
        &erc20
    ));
}

#[test]
fn hardhat_three_is_detected_and_supports_npm_prefix() {
    let tree = Tree::new();
    tree.write("package.json", "{\"devDependencies\":{\"hardhat\":\"^3.0.0\"}}");
    tree.write(
        "hardhat.config.ts",
        "import { defineConfig } from \"hardhat/config\";\nexport default defineConfig({ solidity: { profiles: { default: { version: \"0.8.28\" } } }, paths: { sources: { solidity: [\"./contracts\", \"./more\"] } } });\n",
    );
    let erc20 = tree.write("node_modules/@openzeppelin/contracts/token/ERC20/ERC20.sol", TOKEN);
    tree.write("node_modules/@openzeppelin/contracts/package.json", "{\"version\":\"5.0.0\"}");
    let main = tree.write("contracts/Main.sol", "");
    let set = ProjectSet::new();
    set.set_workspace_folders(vec![tree.root.clone()]);
    let project = set.project_for_file(&main);
    assert_eq!(project.frameworks, vec![Framework::HardhatThree]);
    assert_eq!(project.settings.versions, vec!["0.8.28".to_string()]);
    assert!(project.source_folders.contains(&tree.path("more")));
    assert!(same(
        resolve_import(&project, &main, "npm/@openzeppelin/contracts@5.0.0/token/ERC20/ERC20.sol"),
        &erc20
    ));
    assert!(same(resolve_import(&project, &main, "project/contracts/Main.sol"), &main));
}

#[test]
fn ape_project_uses_package_store_remapping() {
    let tree = Tree::new();
    tree.write(
        "ape-config.yaml",
        "contracts_folder: src\nsolidity:\n  version: 0.8.19\n  import_remapping:\n    - \"@openzeppelin=openzeppelin/v4.4.2\"\n",
    );
    let erc20 = tree.write(".ape/packages/openzeppelin/v4.4.2/contracts/token/ERC20/ERC20.sol", TOKEN);
    let main = tree.write("src/Main.sol", "");
    let set = ProjectSet::new();
    set.set_workspace_folders(vec![tree.root.clone()]);
    let project = set.project_for_file(&main);
    assert_eq!(project.frameworks, vec![Framework::Ape]);
    assert_eq!(project.settings.versions, vec!["0.8.19".to_string()]);
    assert!(same(
        resolve_import(&project, &main, "@openzeppelin/contracts/token/ERC20/ERC20.sol"),
        &erc20
    ));
}

#[test]
fn brownie_reads_remappings_and_versions() {
    let tree = Tree::new();
    tree.write(
        "brownie-config.yaml",
        "dependencies:\n  - OpenZeppelin/openzeppelin-contracts@4.4.2\ncompiler:\n  solc:\n    version: 0.8.10\n    optimizer:\n      enabled: true\n      runs: 300\n    remappings:\n      - \"@openzeppelin=OpenZeppelin/openzeppelin-contracts@4.4.2\"\n",
    );
    let main = tree.write("contracts/Main.sol", "");
    let set = ProjectSet::new();
    set.set_workspace_folders(vec![tree.root.clone()]);
    let mut project = (*set.project_for_file(&main)).clone();
    assert_eq!(project.frameworks, vec![Framework::Brownie]);
    assert_eq!(project.settings.optimizer_runs, Some(300));
    let store = tree.path("store");
    let erc20 = tree.write("store/OpenZeppelin/openzeppelin-contracts@4.4.2/contracts/token/ERC20/ERC20.sol", TOKEN);
    project.package_stores.push(store);
    assert!(same(
        resolve_import(&project, &main, "@openzeppelin/contracts/token/ERC20/ERC20.sol"),
        &erc20
    ));
}

#[test]
fn truffle_reads_contracts_directory() {
    let tree = Tree::new();
    tree.write(
        "truffle-config.js",
        "module.exports = { contracts_directory: './sol', compilers: { solc: { version: \"0.8.17\", settings: { optimizer: { enabled: false, runs: 1 } } } } };",
    );
    let erc20 = tree.write("node_modules/@openzeppelin/contracts/token/ERC20/ERC20.sol", TOKEN);
    let main = tree.write("sol/Main.sol", "");
    let set = ProjectSet::new();
    set.set_workspace_folders(vec![tree.root.clone()]);
    let project = set.project_for_file(&main);
    assert_eq!(project.frameworks, vec![Framework::Truffle]);
    assert_eq!(project.settings.versions, vec!["0.8.17".to_string()]);
    assert_eq!(project.settings.optimizer_enabled, Some(false));
    assert!(same(
        resolve_import(&project, &main, "@openzeppelin/contracts/token/ERC20/ERC20.sol"),
        &erc20
    ));
}

#[test]
fn hybrid_project_merges_both() {
    let tree = Tree::new();
    tree.write("package.json", "{\"devDependencies\":{\"hardhat\":\"2.22.0\"}}");
    tree.write("hardhat.config.js", "module.exports = { solidity: \"0.8.20\" };");
    tree.write("foundry.toml", "[profile.default]\nsrc = \"contracts\"\n");
    let main = tree.write("contracts/Main.sol", "");
    let set = ProjectSet::new();
    set.set_workspace_folders(vec![tree.root.clone()]);
    let project = set.project_for_file(&main);
    assert!(project.has(Framework::Foundry) && project.has(Framework::HardhatTwo));
    assert_eq!(project.framework_title(), "Foundry + Hardhat 2");
}

#[test]
fn monorepo_picks_nearest_project_and_skips_dependency_markers() {
    let tree = Tree::new();
    tree.write("apps/web/package.json", "{}");
    tree.write("packages/contracts/hardhat.config.ts", "export default { solidity: \"0.8.20\" };");
    tree.write("packages/contracts/package.json", "{\"devDependencies\":{\"hardhat\":\"2.0.0\"}}");
    let hardhat_file = tree.write("packages/contracts/contracts/A.sol", "");
    tree.write("services/x/contracts/foundry.toml", "[profile.default]\n");
    let foundry_file = tree.write("services/x/contracts/src/B.sol", "");
    tree.write("services/x/contracts/lib/dep/foundry.toml", "[profile.default]\n");
    let dependency_file = tree.write("services/x/contracts/lib/dep/src/C.sol", "");
    let lonely = tree.write("scripts/Lonely.sol", "");
    let set = ProjectSet::new();
    set.set_workspace_folders(vec![tree.root.clone()]);
    assert_eq!(set.root_for_file(&hardhat_file), tree.path("packages/contracts"));
    assert_eq!(set.root_for_file(&foundry_file), tree.path("services/x/contracts"));
    assert_eq!(set.root_for_file(&dependency_file), tree.path("services/x/contracts"));
    assert_eq!(set.root_for_file(&lonely), tree.root);
    let mut roots = set.all_roots();
    roots.sort();
    assert_eq!(roots, vec![tree.path("packages/contracts"), tree.path("services/x/contracts")]);
}

#[test]
fn single_file_finds_node_modules_above() {
    let tree = Tree::new();
    tree.write("package.json", "{}");
    let erc20 = tree.write("node_modules/@openzeppelin/contracts/token/ERC20/ERC20.sol", TOKEN);
    let main = tree.write("deep/er/Main.sol", "");
    let set = ProjectSet::new();
    set.set_workspace_folders(vec![tree.root.clone()]);
    let project = set.project_for_file(&main);
    assert!(project.frameworks.is_empty());
    assert!(same(
        resolve_import(&project, &main, "@openzeppelin/contracts/token/ERC20/ERC20.sol"),
        &erc20
    ));
}
