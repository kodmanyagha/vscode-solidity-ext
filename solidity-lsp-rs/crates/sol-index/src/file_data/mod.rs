mod build;

use crate::model::{Symbol, SymbolKind, Target};
use build::SymbolBuilder;
use rustc_hash::FxHashMap;
use sol_syntax::ast::{ImportKind, Item, Name, TypeName};
use sol_syntax::{LineIndex, SourceFile, Span};
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct ImportInfo {
    pub path: String,
    pub path_span: Span,
    pub kind: ImportKind,
    pub span: Span,
}

#[derive(Debug, Clone)]
pub struct UsingInfo {
    pub contract: Option<usize>,
    pub library: Vec<Name>,
    pub functions: Vec<Vec<Name>>,
    pub for_type: Option<TypeName>,
}

pub struct FileData {
    pub path: Arc<Path>,
    pub text: Arc<str>,
    pub line_index: LineIndex,
    pub syntax: SourceFile,
    pub symbols: Vec<Symbol>,
    pub by_start: FxHashMap<u32, usize>,
    pub top_level: FxHashMap<String, Vec<usize>>,
    pub members: FxHashMap<usize, FxHashMap<String, Vec<usize>>>,
    pub imports: Vec<ImportInfo>,
    pub usings: Vec<UsingInfo>,
}

impl FileData {
    pub fn new(path: Arc<Path>, text: Arc<str>) -> FileData {
        let syntax = sol_syntax::parse(&text);
        let mut builder = SymbolBuilder::new(&text);
        builder.add_items(&syntax.items, None);
        let symbols = builder.symbols;
        let mut by_start = FxHashMap::default();
        let mut top_level: FxHashMap<String, Vec<usize>> = FxHashMap::default();
        let mut members: FxHashMap<usize, FxHashMap<String, Vec<usize>>> = FxHashMap::default();
        for (index, symbol) in symbols.iter().enumerate() {
            by_start.insert(symbol.name_span.start, index);
            if symbol.kind.is_local() {
                continue;
            }
            match symbol.parent {
                None => top_level.entry(symbol.name.clone()).or_default().push(index),
                Some(parent) => {
                    members.entry(parent).or_default().entry(symbol.name.clone()).or_default().push(index)
                }
            }
        }
        let imports = syntax
            .items
            .iter()
            .filter_map(|item| match item {
                Item::Import(import) => Some(ImportInfo {
                    path: import.path.clone(),
                    path_span: import.path_span,
                    kind: import.kind.clone(),
                    span: import.span,
                }),
                _ => None,
            })
            .collect();
        let usings = collect_usings(&syntax.items, &by_start);
        let line_index = LineIndex::new(&text);
        FileData { path, text, line_index, syntax, symbols, by_start, top_level, members, imports, usings }
    }

    pub fn target_of(&self, symbol_index: usize) -> Target {
        Target { file: self.path.clone(), name_start: self.symbols[symbol_index].name_span.start }
    }

    pub fn symbol_for(&self, target: &Target) -> Option<(usize, &Symbol)> {
        let index = *self.by_start.get(&target.name_start)?;
        Some((index, &self.symbols[index]))
    }

    pub fn member_indexes(&self, parent: usize, name: &str) -> Vec<usize> {
        self.members.get(&parent).and_then(|map| map.get(name)).cloned().unwrap_or_default()
    }

    pub fn all_members(&self, parent: usize) -> Vec<usize> {
        let Some(map) = self.members.get(&parent) else { return Vec::new() };
        let mut found: Vec<usize> = map.values().flatten().copied().collect();
        found.sort_unstable();
        found
    }

    pub fn doc_text(&self, symbol: &Symbol) -> Option<String> {
        let span = symbol.doc?;
        Some(span.text(&self.text).to_string())
    }

    pub fn contract_indexes(&self) -> Vec<usize> {
        self.symbols
            .iter()
            .enumerate()
            .filter(|(_, symbol)| symbol.kind.is_contract_like())
            .map(|(index, _)| index)
            .collect()
    }

    pub fn enclosing_contract(&self, offset: usize) -> Option<usize> {
        self.symbols
            .iter()
            .enumerate()
            .filter(|(_, symbol)| symbol.kind.is_contract_like() && symbol.span.contains(offset))
            .min_by_key(|(_, symbol)| symbol.span.end - symbol.span.start)
            .map(|(index, _)| index)
    }

    pub fn is_contract_like(&self, index: usize) -> bool {
        self.symbols[index].kind.is_contract_like()
    }

    pub fn kind_of(&self, index: usize) -> SymbolKind {
        self.symbols[index].kind
    }
}

fn collect_usings(items: &[Item], by_start: &FxHashMap<u32, usize>) -> Vec<UsingInfo> {
    let mut usings = Vec::new();
    for item in items {
        match item {
            Item::Using(using) => usings.push(using_info(using, None)),
            Item::Contract(contract) => {
                let owner = by_start.get(&contract.name.span.start).copied();
                for member in &contract.members {
                    if let Item::Using(using) = member {
                        usings.push(using_info(using, owner));
                    }
                }
            }
            _ => {}
        }
    }
    usings
}

fn using_info(using: &sol_syntax::ast::UsingDirective, contract: Option<usize>) -> UsingInfo {
    UsingInfo {
        contract,
        library: using.library.clone(),
        functions: using.functions.clone(),
        for_type: using.for_type.clone(),
    }
}
