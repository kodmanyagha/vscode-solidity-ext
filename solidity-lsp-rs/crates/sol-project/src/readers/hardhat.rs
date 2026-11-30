use super::node_package::{dependency_version, major_version};
use super::script_text::{find_block, quoted_strings, read_compiler_settings, read_string, without_comments};
use crate::framework::Framework;
use crate::project::Project;
use std::path::Path;

pub fn hardhat_framework(root: &Path, config_text: &str) -> Framework {
    if let Some(version) = dependency_version(root, "hardhat") {
        if major_version(&version) == Some(3) {
            return Framework::HardhatThree;
        }
        if major_version(&version).is_some() {
            return Framework::HardhatTwo;
        }
    }
    let looks_like_three = config_text.contains("defineConfig")
        || config_text.contains("profiles")
        || config_text.contains("@nomicfoundation/hardhat-toolbox-mocha-ethers")
        || config_text.contains("hardhat-ethers");
    if looks_like_three && config_text.contains("plugins") {
        return Framework::HardhatThree;
    }
    Framework::HardhatTwo
}

pub fn read_hardhat(project: &mut Project, config_path: &Path) {
    let root = project.root.clone();
    project.config_files.push(config_path.to_path_buf());
    let raw = std::fs::read_to_string(config_path).unwrap_or_default();
    let text = without_comments(&raw);
    let framework = hardhat_framework(&root, &text);
    project.frameworks.push(framework);
    let mut folders = source_folders(&text, framework);
    if folders.is_empty() {
        folders.push("contracts".to_string());
    }
    for folder in folders {
        project.add_source_folder(root.join(folder));
    }
    if framework == Framework::HardhatThree {
        project.add_source_folder(root.join("test"));
    }
    project.add_library_folder(root.join("node_modules"));
    let settings = read_compiler_settings(&text);
    if settings.versions.is_empty() && settings.optimizer_enabled.is_none() {
        project.notes.push("hardhat config looked dynamic; defaults are used for compiler settings".to_string());
    }
    project.settings = settings;
}

fn source_folders(text: &str, framework: Framework) -> Vec<String> {
    let Some(paths) = find_block(text, "paths") else { return Vec::new() };
    if framework == Framework::HardhatThree {
        if let Some(block) = find_block(paths, "sources") {
            let found = match find_block(block, "solidity") {
                Some(inner) => quoted_strings(inner),
                None => quoted_strings(block),
            };
            if !found.is_empty() {
                return found;
            }
        }
        if let Some(solidity) = read_string(paths, "solidity") {
            return vec![solidity];
        }
    }
    if let Some(single) = read_string(paths, "sources") {
        return vec![single];
    }
    Vec::new()
}
