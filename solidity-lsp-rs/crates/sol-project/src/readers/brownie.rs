use super::yaml_value::{path_value, read_yaml, text_list, text_of};
use crate::framework::Framework;
use crate::project::Project;
use crate::remapping::Remapping;
use std::path::{Path, PathBuf};

pub fn read_brownie(project: &mut Project, config_path: &Path) {
    let root = project.root.clone();
    project.frameworks.push(Framework::Brownie);
    project.config_files.push(config_path.to_path_buf());
    let value = read_yaml(&std::fs::read_to_string(config_path).unwrap_or_default());
    project.add_source_folder(root.join("contracts"));
    project.add_source_folder(root.join("interfaces"));
    project.add_library_folder(root.join("node_modules"));
    if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
        project.package_stores.push(home.join(".brownie").join("packages"));
    }
    for line in text_list(path_value(&value, &["compiler", "solc", "remappings"])) {
        if let Some(remapping) = Remapping::parse(&line) {
            project.add_remapping(remapping);
        }
    }
    if let Some(version) = path_value(&value, &["compiler", "solc", "version"]).and_then(text_of) {
        project.settings.versions.push(version);
    }
    if let Some(optimizer) = path_value(&value, &["compiler", "solc", "optimizer"]) {
        project.settings.optimizer_enabled = optimizer.get("enabled").and_then(|item| item.as_bool());
        project.settings.optimizer_runs = optimizer.get("runs").and_then(|item| item.as_u64()).map(|runs| runs as u32);
    }
}
