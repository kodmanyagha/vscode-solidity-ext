use super::location::Location;
use super::signature_text::header_text;
use crate::model::SymbolKind;
use crate::Index;
use sol_syntax::Span;
use std::path::Path;

pub struct DocumentSymbol {
    pub name: String,
    pub detail: String,
    pub kind: SymbolKind,
    pub span: Span,
    pub name_span: Span,
    pub children: Vec<DocumentSymbol>,
}

pub struct WorkspaceSymbol {
    pub location: Location,
    pub name: String,
    pub kind: SymbolKind,
    pub container: Option<String>,
}

impl Index {
    pub fn document_symbols(&self, path: &Path) -> Vec<DocumentSymbol> {
        let Some(file) = self.get(path) else { return Vec::new() };
        let mut roots = Vec::new();
        for (index, symbol) in file.symbols.iter().enumerate() {
            if symbol.parent.is_none() && !symbol.kind.is_local() {
                roots.push(self.build_document_symbol(&file, index));
            }
        }
        roots
    }

    fn build_document_symbol(&self, file: &crate::file_data::FileData, index: usize) -> DocumentSymbol {
        let symbol = &file.symbols[index];
        let children = file
            .all_members(index)
            .into_iter()
            .map(|child| self.build_document_symbol(file, child))
            .collect();
        let detail = match symbol.kind {
            kind if kind.is_function_like() || kind == SymbolKind::Event || kind == SymbolKind::Error => {
                let types: Vec<String> = symbol.parameters.iter().map(|item| item.type_text.clone()).collect();
                format!("({})", types.join(", "))
            }
            SymbolKind::StateVariable | SymbolKind::Constant | SymbolKind::Field => {
                symbol.type_name.as_ref().map(|item| item.span().text(&file.text).to_string()).unwrap_or_default()
            }
            _ => String::new(),
        };
        let _ = header_text;
        DocumentSymbol {
            name: symbol.name.clone(),
            detail,
            kind: symbol.kind,
            span: symbol.span,
            name_span: symbol.name_span,
            children,
        }
    }

    pub fn workspace_symbols(&self, query: &str) -> Vec<WorkspaceSymbol> {
        let wanted = query.to_lowercase();
        let mut found = Vec::new();
        for file in self.loaded_files() {
            if is_library_path(&file.path) {
                continue;
            }
            for symbol in &file.symbols {
                if symbol.kind.is_local() || !matches_query(&symbol.name, &wanted) {
                    continue;
                }
                let container = symbol.parent.map(|parent| file.symbols[parent].name.clone());
                found.push(WorkspaceSymbol {
                    location: Location { path: file.path.clone(), span: symbol.name_span },
                    name: symbol.name.clone(),
                    kind: symbol.kind,
                    container,
                });
                if found.len() >= 300 {
                    return found;
                }
            }
        }
        found
    }
}

pub fn is_library_path(path: &Path) -> bool {
    path.components().any(|part| {
        let name = part.as_os_str().to_str().unwrap_or("");
        name == "node_modules" || name == "lib" || name == ".ape" || name == "dependencies"
    })
}

fn matches_query(name: &str, wanted: &str) -> bool {
    if wanted.is_empty() {
        return true;
    }
    let lowered = name.to_lowercase();
    if lowered.contains(wanted) {
        return true;
    }
    let mut remaining = lowered.chars();
    wanted.chars().all(|letter| remaining.any(|item| item == letter))
}
