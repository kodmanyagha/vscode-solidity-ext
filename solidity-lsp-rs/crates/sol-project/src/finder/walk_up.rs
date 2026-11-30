use crate::readers::has_marker;
use std::path::{Path, PathBuf};

const DEPENDENCY_FOLDERS: [&str; 5] = ["lib", "node_modules", "dependencies", "packages", ".ape"];

fn is_inside_dependency_folder(folder: &Path) -> bool {
    let Some(parent) = folder.parent() else { return false };
    let parent_name = parent.file_name().and_then(|item| item.to_str()).unwrap_or("");
    DEPENDENCY_FOLDERS.contains(&parent_name)
}

pub fn marker_root_above(file: &Path, limit: Option<&Path>) -> Option<PathBuf> {
    let mut first_dependency_match: Option<PathBuf> = None;
    let mut current = file.parent();
    while let Some(folder) = current {
        if has_marker(folder) {
            if !is_inside_dependency_folder(folder) {
                return Some(folder.to_path_buf());
            }
            if first_dependency_match.is_none() {
                first_dependency_match = Some(folder.to_path_buf());
            }
        }
        if limit.is_some_and(|stop| stop == folder) {
            break;
        }
        current = folder.parent();
    }
    first_dependency_match
}

pub fn plain_root_above(file: &Path, limit: Option<&Path>) -> PathBuf {
    let mut current = file.parent();
    while let Some(folder) = current {
        let looks_like_root = folder.join("package.json").is_file()
            || folder.join("node_modules").is_dir()
            || folder.join("remappings.txt").is_file()
            || folder.join("lib").is_dir();
        if looks_like_root {
            return folder.to_path_buf();
        }
        if limit.is_some_and(|stop| stop == folder) {
            break;
        }
        current = folder.parent();
    }
    match limit {
        Some(stop) => stop.to_path_buf(),
        None => file.parent().map(Path::to_path_buf).unwrap_or_default(),
    }
}
