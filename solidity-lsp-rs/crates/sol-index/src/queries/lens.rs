use crate::model::SymbolKind;
use crate::Index;
use sol_syntax::Span;
use std::path::Path;

pub struct Lens {
    pub span: Span,
    pub count: usize,
}

impl Index {
    pub fn lenses(&self, path: &Path) -> Vec<Lens> {
        let Some(file) = self.get(path) else { return Vec::new() };
        let counts = self.reference_counts();
        let mut lenses = Vec::new();
        for (index, symbol) in file.symbols.iter().enumerate() {
            let wanted = symbol.kind.is_contract_like()
                || symbol.kind.is_function_like() && symbol.kind != SymbolKind::Constructor
                || matches!(symbol.kind, SymbolKind::Event | SymbolKind::Error | SymbolKind::Struct | SymbolKind::Enum);
            if !wanted {
                continue;
            }
            let count = counts.get(&file.target_of(index)).copied().unwrap_or(0);
            lenses.push(Lens { span: symbol.name_span, count });
        }
        lenses
    }
}
