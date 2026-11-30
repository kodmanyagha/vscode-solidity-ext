use super::yaml_value::{path_value, read_yaml, text_list, text_of};
use crate::framework::Framework;
use crate::project::Project;
use crate::remapping::Remapping;
use std::path::{Path, PathBuf};

fn home_folder() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

pub fn read_ape(project: &mut Project, config_path: &Path) {
    let root = project.root.clone();
    project.frameworks.push(Framework::Ape);
    project.config_files.push(config_path.to_path_buf());
    let value = read_yaml(&std::fs::read_to_string(config_path).unwrap_or_default());
    let folder = value
        .get("contracts_folder")
        .and_then(text_of)
        .unwrap_or_else(|| "contracts".to_string());
    project.add_source_folder(root.join(folder));
    project.package_stores.push(root.join(".ape").join("packages"));
    project.package_stores.push(root.join(".cache"));
    if let Some(home) = home_folder() {
        project.package_stores.push(home.join(".ape").join("packages"));
    }
    project.add_library_folder(root.join("node_modules"));
    for line in text_list(path_value(&value, &["solidity", "import_remapping"])) {
        if let Some(remapping) = Remapping::parse(&line) {
            project.add_remapping(remapping);
        }
    }
    if let Some(version) = path_value(&value, &["solidity", "version"]).and_then(text_of) {
        project.settings.versions.push(version);
    }
    project.settings.evm_version = path_value(&value, &["solidity", "evm_version"]).and_then(text_of);
    project.settings.via_ir = path_value(&value, &["solidity", "via_ir"]).and_then(|item| item.as_bool());
    add_dependency_remappings(project, &value);
}

fn add_dependency_remappings(project: &mut Project, value: &serde_yaml_ng::Value) {
    let Some(serde_yaml_ng::Value::Sequence(dependencies)) = value.get("dependencies") else { return };
    for dependency in dependencies {
        let Some(name) = dependency.get("name").and_then(text_of) else { continue };
        let version = dependency.get("version").and_then(text_of).unwrap_or_default();
        let has_remapping = project.remappings.iter().any(|item| item.target.starts_with(&name));
        if has_remapping {
            continue;
        }
        let suffix = if version.is_empty() { String::new() } else { format!("/v{}", version.trim_start_matches('v')) };
        project.add_remapping(Remapping {
            context: String::new(),
            prefix: format!("@{}", name.rsplit('/').next().unwrap_or(&name)),
            target: format!("{}{}", name, suffix),
        });
    }
}
