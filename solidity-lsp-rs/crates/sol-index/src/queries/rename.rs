use super::location::Location;
use crate::analyze::UseKind;
use crate::Index;
use sol_syntax::Span;
use std::path::Path;

pub struct RenameEdit {
    pub location: Location,
    pub new_text: String,
}

fn is_dependency_path(path: &Path) -> bool {
    path.components().any(|part| {
        let name = part.as_os_str().to_str().unwrap_or("");
        name == "node_modules" || name == "lib" || name == ".ape" || name == "dependencies"
    })
}

pub fn is_valid_name(name: &str) -> bool {
    let mut characters = name.chars();
    let Some(first) = characters.next() else { return false };
    (first.is_ascii_alphabetic() || first == '_' || first == '$')
        && characters.all(|item| item.is_ascii_alphanumeric() || item == '_' || item == '$')
}

impl Index {
    pub fn prepare_rename(&self, path: &Path, offset: usize) -> Option<(Span, String)> {
        let (target, kind, span) = self.target_at(path, offset)?;
        if kind == UseKind::ImportPath || kind == UseKind::Alias {
            return None;
        }
        if is_dependency_path(&target.file) {
            return None;
        }
        let name = self.name_of_target(&target)?;
        let file = self.get(path)?;
        if span.text(&file.text) != name {
            return None;
        }
        Some((span, name))
    }

    pub fn rename(&self, path: &Path, offset: usize, new_name: &str) -> Result<Vec<RenameEdit>, String> {
        if !is_valid_name(new_name) {
            return Err(format!("'{}' is not a valid name", new_name));
        }
        let Some((target, _, _)) = self.target_at(path, offset) else {
            return Err("nothing to rename here".to_string());
        };
        let Some(old_name) = self.name_of_target(&target) else {
            return Err("nothing to rename here".to_string());
        };
        if is_dependency_path(&target.file) {
            return Err("files inside libraries cannot be renamed".to_string());
        }
        let mut edits = Vec::new();
        for location in self.references_to(&target, true) {
            let Some(file) = self.get(&location.path) else { continue };
            if location.span.text(&file.text) == old_name {
                edits.push(RenameEdit { location, new_text: new_name.to_string() });
            }
        }
        Ok(edits)
    }
}
