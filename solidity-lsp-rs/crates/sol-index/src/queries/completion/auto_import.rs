use crate::file_data::FileData;
use crate::model::SymbolKind;
use crate::queries::is_library_path;
use crate::Index;
use sol_project::resolver::import_text_for;
use sol_syntax::ast::Item;
use std::path::Path;
use std::sync::Arc;

pub struct ImportCandidate {
    pub name: String,
    pub from_text: String,
    pub offset: usize,
    pub insert_text: String,
    pub kind: SymbolKind,
}

pub fn import_insert_offset(file: &FileData) -> usize {
    let mut last_end: Option<usize> = None;
    for item in &file.syntax.items {
        if let Item::Import(import) = item {
            last_end = Some(import.span.end as usize);
        }
    }
    let after = last_end.or_else(|| {
        file.syntax.items.iter().rev().find_map(|item| match item {
            Item::Pragma(pragma) => Some(pragma.span.end as usize),
            _ => None,
        })
    });
    match after {
        Some(end) => {
            let rest = &file.text[end.min(file.text.len())..];
            match rest.find('\n') {
                Some(newline) => end + newline + 1,
                None => file.text.len(),
            }
        }
        None => 0,
    }
}

fn importable(kind: SymbolKind) -> bool {
    kind.is_contract_like()
        || matches!(
            kind,
            SymbolKind::Struct | SymbolKind::Enum | SymbolKind::Error | SymbolKind::UserType | SymbolKind::Function | SymbolKind::Constant
        )
}

impl Index {
    pub fn import_candidates(&self, path: &Path, name_start: &str, exact: bool, limit: usize) -> Vec<ImportCandidate> {
        let Some(current) = self.get(path) else { return Vec::new() };
        let project = self.projects.project_for_file(path);
        let wanted = name_start.to_lowercase();
        let offset = import_insert_offset(&current);
        let mut files: Vec<Arc<FileData>> = self.loaded_files();
        files.sort_by_key(|file| (is_library_path(&file.path), file.path.clone()));
        let mut found = Vec::new();
        for other in files {
            if other.path == current.path {
                continue;
            }
            let mut names: Vec<usize> = other.top_level.values().flatten().copied().collect();
            names.sort_unstable();
            for index in names {
                let symbol = &other.symbols[index];
                let matches = if exact { symbol.name == name_start } else { symbol.name.to_lowercase().starts_with(&wanted) };
                if !importable(symbol.kind) || !matches {
                    continue;
                }
                if !self.lookup_global(&current, &symbol.name).is_empty() {
                    continue;
                }
                let from_text = import_text_for(&project, path, &other.path);
                let insert_text = format!("import {{{}}} from \"{}\";\n", symbol.name, from_text);
                found.push(ImportCandidate { name: symbol.name.clone(), from_text, offset, insert_text, kind: symbol.kind });
                if found.len() >= limit {
                    return found;
                }
            }
        }
        found
    }
}
