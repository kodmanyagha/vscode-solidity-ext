use crate::analyze::UseKind;
use crate::model::SymbolKind;
use crate::Index;
use sol_syntax::Span;
use std::path::Path;

pub struct SemanticSpan {
    pub span: Span,
    pub kind: SymbolKind,
    pub is_declaration: bool,
    pub is_readonly: bool,
    pub has_parent: bool,
}

impl Index {
    pub fn semantic_spans(&self, path: &Path) -> Vec<SemanticSpan> {
        let Some(analysis) = self.analysis(path) else { return Vec::new() };
        let mut spans = Vec::new();
        let mut last_start = None;
        for item in &analysis.uses {
            if item.kind == UseKind::ImportPath || last_start == Some(item.span.start) {
                continue;
            }
            let Some(target) = &item.target else { continue };
            let Some((file, index)) = self.file_and_symbol(target) else { continue };
            let symbol = &file.symbols[index];
            last_start = Some(item.span.start);
            spans.push(SemanticSpan {
                span: item.span,
                kind: symbol.kind,
                is_declaration: item.kind == UseKind::Declaration,
                is_readonly: symbol.kind == SymbolKind::Constant,
                has_parent: symbol.parent.is_some(),
            });
        }
        spans
    }
}
