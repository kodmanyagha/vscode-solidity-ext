use crate::Index;
use std::path::Path;

pub struct FoldingRange {
    pub start_line: u32,
    pub end_line: u32,
    pub is_comment: bool,
}

impl Index {
    pub fn folding_ranges(&self, path: &Path) -> Vec<FoldingRange> {
        let Some(file) = self.get(path) else { return Vec::new() };
        let mut ranges = Vec::new();
        let mut add = |start: usize, end: usize, is_comment: bool| {
            let first = file.line_index.position(&file.text, start).line;
            let last = file.line_index.position(&file.text, end).line;
            if last > first {
                ranges.push(FoldingRange { start_line: first, end_line: last, is_comment });
            }
        };
        for symbol in &file.symbols {
            if symbol.kind.is_local() || symbol.kind == SymbolKind::EnumMember || symbol.kind == SymbolKind::Field {
                continue;
            }
            add(symbol.span.start as usize, (symbol.span.end as usize).saturating_sub(1), false);
        }
        for comment in &file.syntax.comments {
            add(comment.span.start as usize, comment.span.end as usize, true);
        }
        ranges
    }
}

use crate::model::SymbolKind;
