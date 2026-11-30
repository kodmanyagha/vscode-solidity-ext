mod ape;
mod brownie;
mod foundry;
mod hardhat;
mod node_package;
mod script_text;
mod truffle;
mod yaml_value;

use crate::project::Project;
use crate::remapping::read_remapping_file;
use std::path::{Path, PathBuf};

pub const HARDHAT_FILES: [&str; 6] = [
    "hardhat.config.ts",
    "hardhat.config.js",
    "hardhat.config.cjs",
    "hardhat.config.mjs",
    "hardhat.config.cts",
    "hardhat.config.mts",
];
pub const APE_FILES: [&str; 3] = ["ape-config.yaml", "ape-config.yml", "ape-config.json"];
pub const BROWNIE_FILES: [&str; 3] = ["brownie-config.yaml", "brownie-config.yml", "brownie-config.json"];
pub const TRUFFLE_FILES: [&str; 2] = ["truffle-config.js", "truffle.js"];

pub fn first_existing(root: &Path, names: &[&str]) -> Option<PathBuf> {
    names.iter().map(|name| root.join(name)).find(|path| path.is_file())
}

pub fn has_marker(folder: &Path) -> bool {
    folder.join("foundry.toml").is_file()
        || first_existing(folder, &HARDHAT_FILES).is_some()
        || first_existing(folder, &APE_FILES).is_some()
        || first_existing(folder, &BROWNIE_FILES).is_some()
        || first_existing(folder, &TRUFFLE_FILES).is_some()
}

pub fn load_project(root: &Path) -> Project {
    let mut project = Project::empty(root.to_path_buf());
    let foundry_file = root.join("foundry.toml");
    if foundry_file.is_file() {
        project.frameworks.push(crate::framework::Framework::Foundry);
        foundry::read_foundry(&mut project, &foundry_file);
    }
    if let Some(file) = first_existing(root, &HARDHAT_FILES) {
        hardhat::read_hardhat(&mut project, &file);
    }
    if let Some(file) = first_existing(root, &APE_FILES) {
        ape::read_ape(&mut project, &file);
    }
    if let Some(file) = first_existing(root, &BROWNIE_FILES) {
        brownie::read_brownie(&mut project, &file);
    }
    if let Some(file) = first_existing(root, &TRUFFLE_FILES) {
        truffle::read_truffle(&mut project, &file);
    }
    for remapping in read_remapping_file(&root.join("remappings.txt")) {
        project.add_remapping(remapping);
    }
    if project.frameworks.is_empty() {
        project.add_library_folder(root.join("node_modules"));
        project.add_library_folder(root.join("lib"));
        project.add_source_folder(root.to_path_buf());
    }
    project
}
