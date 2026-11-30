use rustc_hash::FxHashMap;
use sol_project::resolver::{resolve_import, source_name};
use sol_project::Project;
use sol_syntax::ast::Item;
use std::path::{Path, PathBuf};

pub struct SourceUnit {
    pub key: String,
    pub path: PathBuf,
    pub text: String,
}

#[derive(Default)]
pub struct Closure {
    pub sources: Vec<SourceUnit>,
    pub remappings: Vec<String>,
    pub pragmas: Vec<String>,
    pub missing: Vec<(PathBuf, String)>,
}

fn normalize_key(text: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in text.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|last| *last != "..") {
                    parts.pop();
                } else {
                    parts.push("..");
                }
            }
            other => parts.push(other),
        }
    }
    parts.join("/")
}

fn folder_of(key: &str) -> &str {
    key.rfind('/').map(|index| &key[..index]).unwrap_or("")
}

fn expected_name(importer_key: &str, import_path: &str) -> String {
    if import_path.starts_with("./") || import_path.starts_with("../") {
        let folder = folder_of(importer_key);
        return normalize_key(&format!("{}/{}", folder, import_path));
    }
    import_path.to_string()
}

pub fn collect(project: &Project, entry: &Path, read: &dyn Fn(&Path) -> Option<String>) -> Closure {
    collect_many(project, &[entry.to_path_buf()], read)
}

pub fn collect_many(project: &Project, entries: &[PathBuf], read: &dyn Fn(&Path) -> Option<String>) -> Closure {
    let mut closure = Closure::default();
    let mut keys: FxHashMap<PathBuf, String> = FxHashMap::default();
    let mut queue = Vec::new();
    for entry in entries {
        let entry_path = std::fs::canonicalize(entry).unwrap_or_else(|_| entry.to_path_buf());
        let entry_key = source_name(&project.root, &entry_path);
        if keys.insert(entry_path.clone(), entry_key.clone()).is_none() {
            queue.push((entry_path, entry_key));
        }
    }
    let mut seen_remappings = rustc_hash::FxHashSet::default();
    while let Some((path, key)) = queue.pop() {
        let text = read(&path).or_else(|| std::fs::read_to_string(&path).ok());
        let Some(text) = text else { continue };
        let parsed = sol_syntax::parse(&text);
        for item in &parsed.items {
            match item {
                Item::Pragma(pragma) if pragma.name == "solidity" => closure.pragmas.push(pragma.value.clone()),
                Item::Import(import) => {
                    let Some(found) = resolve_import(project, &path, &import.path) else {
                        closure.missing.push((path.clone(), import.path.clone()));
                        continue;
                    };
                    let expected = expected_name(&key, &import.path);
                    let assigned = match keys.get(&found) {
                        Some(existing) => existing.clone(),
                        None => {
                            let is_relative = import.path.starts_with("./") || import.path.starts_with("../");
                            let name = if is_relative { expected.clone() } else { source_name(&project.root, &found) };
                            keys.insert(found.clone(), name.clone());
                            queue.push((found.clone(), name.clone()));
                            name
                        }
                    };
                    if assigned != expected && seen_remappings.insert((key.clone(), expected.clone())) {
                        closure.remappings.push(format!("{}:{}={}", key, expected, assigned));
                    }
                }
                _ => {}
            }
        }
        closure.sources.push(SourceUnit { key, path, text });
    }
    closure
}
