use crate::readers::has_marker;
use ignore::WalkBuilder;
use std::path::{Path, PathBuf};

const SKIPPED_FOLDERS: [&str; 9] =
    ["node_modules", "target", "out", "artifacts", "cache", "build", "dist", ".git", ".ape"];

pub fn scan_roots(workspace: &Path) -> Vec<PathBuf> {
    let mut roots = Vec::new();
    let walker = WalkBuilder::new(workspace)
        .max_depth(Some(8))
        .follow_links(false)
        .filter_entry(|entry| {
            let name = entry.file_name().to_str().unwrap_or("");
            if SKIPPED_FOLDERS.contains(&name) {
                return false;
            }
            if name == "lib" || name == "dependencies" {
                let parent_has_marker = entry.path().parent().is_some_and(has_marker);
                return !parent_has_marker;
            }
            true
        })
        .build();
    for entry in walker.flatten() {
        let is_folder = entry.file_type().is_some_and(|kind| kind.is_dir());
        if is_folder && has_marker(entry.path()) {
            roots.push(entry.path().to_path_buf());
        }
    }
    roots
}
