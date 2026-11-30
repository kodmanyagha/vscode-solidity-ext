use super::symbols::is_library_path;
use crate::analyze::UseKind;
use crate::model::SymbolKind;
use crate::Index;
use sol_project::resolver::install_hint;
use sol_syntax::ast::{ImportKind, Item};
use sol_syntax::Span;
use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
    Information,
    Hint,
}

#[derive(Debug, Clone)]
pub struct Inspection {
    pub span: Span,
    pub severity: Severity,
    pub message: String,
    pub code: &'static str,
    pub is_unnecessary: bool,
}

impl Index {
    pub fn inspections(&self, path: &Path) -> Vec<Inspection> {
        let Some(file) = self.get(path) else { return Vec::new() };
        let mut found = Vec::new();
        for error in &file.syntax.errors {
            found.push(Inspection {
                span: error.span,
                severity: Severity::Error,
                message: error.message.clone(),
                code: "syntax",
                is_unnecessary: false,
            });
        }
        let project = self.projects.project_for_file(path);
        for import in &file.imports {
            if self.resolve_import_path(path, &import.path).is_none() && !import.path.contains("://") {
                let hint = install_hint(&project, &import.path).map(|text| format!(" (try: {})", text)).unwrap_or_default();
                found.push(Inspection {
                    span: import.path_span,
                    severity: Severity::Error,
                    message: format!("Cannot find '{}'{}", import.path, hint),
                    code: "unresolved-import",
                    is_unnecessary: false,
                });
            }
        }
        if is_library_path(path) {
            return found;
        }
        self.add_unused_checks(path, &mut found);
        self.add_file_header_checks(path, &mut found);
        found
    }

    fn add_unused_checks(&self, path: &Path, found: &mut Vec<Inspection>) {
        let Some(file) = self.get(path) else { return };
        let Some(analysis) = self.analysis(path) else { return };
        let mut used = rustc_hash::FxHashSet::default();
        for item in &analysis.uses {
            if item.kind != UseKind::Declaration {
                if let Some(target) = &item.target {
                    used.insert(target.clone());
                }
            }
        }
        for (index, symbol) in file.symbols.iter().enumerate() {
            if symbol.kind == SymbolKind::LocalVariable && !used.contains(&file.target_of(index)) {
                found.push(Inspection {
                    span: symbol.name_span,
                    severity: Severity::Hint,
                    message: format!("'{}' is never used", symbol.name),
                    code: "unused-variable",
                    is_unnecessary: true,
                });
            }
        }
        for import in &file.imports {
            let ImportKind::Names(names) = &import.kind else { continue };
            for item in names {
                let shown = item.alias.as_ref().unwrap_or(&item.name);
                let used_here = analysis.uses.iter().any(|usage| {
                    usage.kind == UseKind::Reference
                        && usage.span.start != item.name.span.start
                        && usage.span.text(&file.text) == shown.text
                        && usage.target.is_some()
                });
                if !used_here {
                    found.push(Inspection {
                        span: shown.span,
                        severity: Severity::Hint,
                        message: format!("'{}' is imported but never used", shown.text),
                        code: "unused-import",
                        is_unnecessary: true,
                    });
                }
            }
        }
    }

    fn add_file_header_checks(&self, path: &Path, found: &mut Vec<Inspection>) {
        let Some(file) = self.get(path) else { return };
        let has_code = file.syntax.items.iter().any(|item| matches!(item, Item::Contract(_)));
        if !has_code {
            return;
        }
        let head: String = file.text.chars().take(2000).collect();
        if !head.contains("SPDX-License-Identifier") {
            found.push(Inspection {
                span: Span::new(0, 0),
                severity: Severity::Warning,
                message: "SPDX license identifier is missing".to_string(),
                code: "missing-spdx",
                is_unnecessary: false,
            });
        }
        let has_pragma = file.syntax.items.iter().any(|item| matches!(item, Item::Pragma(pragma) if pragma.name == "solidity"));
        if !has_pragma {
            found.push(Inspection {
                span: Span::new(0, 0),
                severity: Severity::Warning,
                message: "'pragma solidity' is missing".to_string(),
                code: "missing-pragma",
                is_unnecessary: false,
            });
        }
    }
}
