use super::path_tools::node_modules_chain;
use crate::project::Project;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Suggestion {
    pub text: String,
    pub is_folder: bool,
}

fn list_folder(folder: &Path, name_start: &str, results: &mut Vec<Suggestion>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || !name.starts_with(name_start) {
            continue;
        }
        let path = entry.path();
        let suggestion = if path.is_dir() {
            Suggestion { text: format!("{}/", name), is_folder: true }
        } else if name.ends_with(".sol") {
            Suggestion { text: name, is_folder: false }
        } else {
            continue;
        };
        if !results.contains(&suggestion) {
            results.push(suggestion);
        }
    }
}

fn base_folders(project: &Project, from_file: &Path) -> Vec<PathBuf> {
    let mut bases = vec![project.root.clone()];
    bases.extend(project.source_folders.iter().cloned());
    bases.extend(project.library_folders.iter().cloned());
    bases.extend(project.package_stores.iter().cloned());
    bases.extend(node_modules_chain(from_file.parent().unwrap_or(&project.root)));
    bases
}

pub fn import_suggestions(project: &Project, from_file: &Path, typed: &str) -> Vec<Suggestion> {
    let mut results = Vec::new();
    let (folder_part, name_start) = match typed.rfind('/') {
        Some(index) => (&typed[..=index], &typed[index + 1..]),
        None => ("", typed),
    };
    if typed.starts_with('.') {
        if let Some(parent) = from_file.parent() {
            list_folder(&parent.join(folder_part), name_start, &mut results);
        }
        if folder_part.is_empty() {
            results.push(Suggestion { text: "./".to_string(), is_folder: true });
            results.push(Suggestion { text: "../".to_string(), is_folder: true });
        }
        return results;
    }
    for remapping in &project.remappings {
        if remapping.prefix.starts_with(typed) {
            let text = remapping.prefix[folder_part.len()..].to_string();
            let suggestion = Suggestion { is_folder: text.ends_with('/'), text };
            if !results.contains(&suggestion) {
                results.push(suggestion);
            }
        } else if typed.starts_with(&remapping.prefix) {
            let rest = &folder_part[remapping.prefix.len().min(folder_part.len())..];
            let target = project.root.join(&remapping.target);
            list_folder(&target.join(rest), name_start, &mut results);
            for store in &project.package_stores {
                list_folder(&store.join(&remapping.target).join(rest), name_start, &mut results);
            }
        }
    }
    for base in base_folders(project, from_file) {
        list_folder(&base.join(folder_part), name_start, &mut results);
        if !folder_part.is_empty() && !folder_part.contains('/') {
            continue;
        }
    }
    results
}
