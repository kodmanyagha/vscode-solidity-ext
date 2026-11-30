use std::path::{Component, Path, PathBuf};

pub fn clean(path: &Path) -> PathBuf {
    let mut result = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !result.pop() {
                    result.push("..");
                }
            }
            other => result.push(other.as_os_str()),
        }
    }
    result
}

pub fn existing_file(path: &Path) -> Option<PathBuf> {
    let cleaned = clean(path);
    if cleaned.is_file() {
        return Some(std::fs::canonicalize(&cleaned).unwrap_or(cleaned));
    }
    None
}

pub fn node_modules_chain(start: &Path) -> Vec<PathBuf> {
    let mut chain = Vec::new();
    let mut current = Some(start);
    while let Some(folder) = current {
        let candidate = folder.join("node_modules");
        if candidate.is_dir() {
            chain.push(candidate);
        }
        current = folder.parent();
    }
    chain
}

pub fn source_name(root: &Path, file: &Path) -> String {
    let relative = file.strip_prefix(root).unwrap_or(file);
    relative.to_string_lossy().replace('\\', "/")
}

pub fn relative_import(from_file: &Path, to_file: &Path) -> String {
    let from_parts: Vec<_> = from_file.parent().unwrap_or(Path::new("")).components().collect();
    let to_parts: Vec<_> = to_file.components().collect();
    let mut shared = 0;
    while shared < from_parts.len() && shared < to_parts.len() && from_parts[shared] == to_parts[shared] {
        shared += 1;
    }
    let mut pieces: Vec<String> = Vec::new();
    for _ in shared..from_parts.len() {
        pieces.push("..".to_string());
    }
    for part in &to_parts[shared..] {
        pieces.push(part.as_os_str().to_string_lossy().to_string());
    }
    let joined = pieces.join("/");
    if joined.starts_with("..") {
        joined
    } else {
        format!("./{}", joined)
    }
}
