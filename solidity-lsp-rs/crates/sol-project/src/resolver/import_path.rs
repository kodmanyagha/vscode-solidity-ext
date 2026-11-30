use super::path_tools::{existing_file, node_modules_chain, source_name};
use crate::framework::Framework;
use crate::project::Project;
use crate::remapping::best_remapping;
use std::path::{Path, PathBuf};

pub fn resolve_import(project: &Project, from_file: &Path, import_path: &str) -> Option<PathBuf> {
    if import_path.is_empty() {
        return None;
    }
    if import_path.starts_with("./") || import_path.starts_with("../") {
        let folder = from_file.parent()?;
        return existing_file(&folder.join(import_path));
    }
    if let Some(stripped) = import_path.strip_prefix("file://") {
        return existing_file(Path::new(stripped));
    }
    let importing_name = source_name(&project.root, from_file);
    if let Some(remapping) = best_remapping(&project.remappings, &importing_name, import_path) {
        let rest = &import_path[remapping.prefix.len()..];
        let replaced = format!("{}{}", remapping.target, rest);
        if let Some(found) = resolve_target(project, from_file, &replaced) {
            return Some(found);
        }
    }
    if project.has(Framework::HardhatThree) {
        if let Some(found) = resolve_hardhat_three(project, from_file, import_path) {
            return Some(found);
        }
    }
    resolve_target(project, from_file, import_path)
}

fn resolve_hardhat_three(project: &Project, from_file: &Path, import_path: &str) -> Option<PathBuf> {
    if let Some(rest) = import_path.strip_prefix("project/") {
        return existing_file(&project.root.join(rest));
    }
    let rest = import_path.strip_prefix("npm/")?;
    let (package_part, file_part) = split_package(rest);
    let package = package_part.rsplit_once('@').filter(|(name, _)| !name.is_empty()).map(|(name, _)| name).unwrap_or(&package_part);
    for modules in node_modules_chain(from_file.parent().unwrap_or(&project.root)) {
        if let Some(found) = existing_file(&modules.join(package).join(&file_part)) {
            return Some(found);
        }
    }
    None
}

fn split_package(path: &str) -> (String, String) {
    let mut parts = path.splitn(3, '/');
    let first = parts.next().unwrap_or("");
    if first.starts_with('@') {
        let second = parts.next().unwrap_or("");
        let rest = parts.next().unwrap_or("");
        return (format!("{}/{}", first, second), rest.to_string());
    }
    let rest: Vec<&str> = parts.collect();
    (first.to_string(), rest.join("/"))
}

pub fn resolve_target(project: &Project, from_file: &Path, text: &str) -> Option<PathBuf> {
    let direct = Path::new(text);
    if direct.is_absolute() {
        if let Some(found) = existing_file(direct) {
            return Some(found);
        }
    }
    let mut bases: Vec<PathBuf> = vec![project.root.clone()];
    bases.extend(project.source_folders.iter().cloned());
    bases.extend(project.library_folders.iter().cloned());
    bases.extend(project.package_stores.iter().cloned());
    for base in &bases {
        if let Some(found) = existing_file(&base.join(text)) {
            return Some(found);
        }
    }
    let start = from_file.parent().unwrap_or(&project.root);
    for modules in node_modules_chain(start) {
        if let Some(found) = existing_file(&modules.join(text)) {
            return Some(found);
        }
    }
    for modules in node_modules_chain(&project.root) {
        if let Some(found) = existing_file(&modules.join(text)) {
            return Some(found);
        }
    }
    resolve_in_library_packages(project, text)
}

fn resolve_in_library_packages(project: &Project, text: &str) -> Option<PathBuf> {
    for library in &project.library_folders {
        let Ok(entries) = std::fs::read_dir(library) else { continue };
        for entry in entries.flatten() {
            let package = entry.path();
            for inner in ["", "src", "contracts"] {
                if let Some(found) = existing_file(&package.join(inner).join(text)) {
                    return Some(found);
                }
            }
        }
    }
    None
}
