mod auto_import;
mod item;
mod keywords;
mod members;
mod text_scan;

pub use auto_import::{import_insert_offset, ImportCandidate};
pub use item::{CompletionItem, CompletionKind};
pub use text_scan::{chain_start, word_start};

use crate::analyze::{scope_at, Walker};
use crate::lookup::magic;
use crate::model::{SymbolKind, Ty};
use crate::Index;
use keywords::{keyword_items, snippet_items, Level, NATSPEC_TAGS};
use members::kind_for;
use sol_project::resolver::import_suggestions;
use std::path::Path;
use text_scan::{line_start, previous_word, statement_prefix};

const KNOWN_VERSIONS: [&str; 8] = ["0.8.30", "0.8.28", "0.8.26", "0.8.24", "0.8.20", "0.8.19", "0.7.6", "0.6.12"];

impl Index {
    pub fn complete(&self, path: &Path, offset: usize) -> Vec<CompletionItem> {
        let Some(file) = self.get(path) else { return Vec::new() };
        let text = file.text.clone();
        let offset = offset.min(text.len());
        if let Some(items) = self.complete_comment(&file, offset) {
            return items;
        }
        let prefix_text = statement_prefix(&text, offset);
        let trimmed = prefix_text.trim_start();
        if trimmed.starts_with("import") {
            if let Some(items) = self.complete_import_path(path, trimmed) {
                return items;
            }
        }
        if trimmed.starts_with("pragma") {
            return pragma_items(trimmed);
        }
        let start = word_start(&text, offset);
        if start > 0 {
            let before = text[..start].trim_end();
            if before.ends_with('.') {
                return self.complete_member(&file, offset, before.len() - 1);
            }
        }
        self.complete_identifier(&file, offset, start)
    }

    fn complete_comment(&self, file: &crate::file_data::FileData, offset: usize) -> Option<Vec<CompletionItem>> {
        let inside = file.syntax.comments.iter().find(|comment| {
            (comment.span.start as usize) < offset && offset <= comment.span.end as usize
        })?;
        let line = &file.text[line_start(&file.text, offset)..offset];
        let is_doc = inside.is_doc;
        if !is_doc || !line.contains('@') && !line.trim_start_matches(['/', '*', ' ']).is_empty() {
            return Some(Vec::new());
        }
        let items = NATSPEC_TAGS
            .iter()
            .map(|(tag, detail)| {
                let mut item = CompletionItem::simple(tag, CompletionKind::Keyword);
                item.detail = Some(detail.to_string());
                item.insert_text = Some(tag.trim_start_matches('@').to_string());
                item
            })
            .collect();
        Some(items)
    }

    fn complete_import_path(&self, path: &Path, statement: &str) -> Option<Vec<CompletionItem>> {
        let quote_count = statement.matches(['"', '\'']).count();
        if quote_count.is_multiple_of(2) {
            return None;
        }
        let quote_at = statement.rfind(['"', '\''])?;
        let typed = &statement[quote_at + 1..];
        let project = self.projects.project_for_file(path);
        let items = import_suggestions(&project, path, typed)
            .into_iter()
            .map(|suggestion| {
                let kind = if suggestion.is_folder { CompletionKind::Folder } else { CompletionKind::File };
                CompletionItem::simple(&suggestion.text, kind)
            })
            .collect();
        Some(items)
    }

    fn complete_member(&self, file: &std::sync::Arc<crate::file_data::FileData>, offset: usize, dot_end: usize) -> Vec<CompletionItem> {
        let Some(start) = chain_start(&file.text, dot_end) else { return Vec::new() };
        let receiver = &file.text[start..dot_end];
        let Some(expression) = sol_syntax::parse_expression_text(receiver.trim()) else { return Vec::new() };
        let captured = scope_at(self, file, offset);
        let current = captured.contract.clone();
        let mut walker = Walker::with_captured(self, file, captured);
        let ty = walker.expression(&expression);
        self.member_items(file, current.as_ref(), &ty)
    }

    fn level_at(&self, file: &crate::file_data::FileData, offset: usize) -> Level {
        let function = file
            .symbols
            .iter()
            .filter(|symbol| symbol.kind.is_function_like() && symbol.span.contains(offset))
            .min_by_key(|symbol| symbol.span.end - symbol.span.start);
        if let Some(symbol) = function {
            let header = &file.text[symbol.span.start as usize..offset];
            if header.contains('{') {
                return Level::FunctionBody;
            }
        }
        if file.enclosing_contract(offset).is_some() {
            return Level::ContractBody;
        }
        Level::TopLevel
    }

    fn complete_identifier(&self, file: &std::sync::Arc<crate::file_data::FileData>, offset: usize, start: usize) -> Vec<CompletionItem> {
        let level = self.level_at(file, offset);
        let previous = previous_word(&file.text, start);
        let mut items = Vec::new();
        let wanted_kinds: Option<&[SymbolKind]> = match previous {
            "is" | "new" => Some(&[SymbolKind::Contract, SymbolKind::Interface, SymbolKind::Library]),
            "emit" => Some(&[SymbolKind::Event]),
            "revert" => Some(&[SymbolKind::Error]),
            _ => None,
        };
        let captured = scope_at(self, file, offset);
        let current = captured.contract.clone();
        if wanted_kinds.is_none() {
            for local in &captured.locals {
                if let Some(item) = self.target_item(&local.target) {
                    items.push(item);
                }
            }
        }
        if let Some(contract) = &current {
            for member in self.all_members(contract) {
                if let Some((member_file, index)) = self.file_and_symbol(&member) {
                    let kind = member_file.symbols[index].kind;
                    let skip = matches!(kind, SymbolKind::Constructor | SymbolKind::Fallback | SymbolKind::Receive)
                        || kind == SymbolKind::Modifier && level == Level::FunctionBody;
                    if !skip {
                        items.push(self.symbol_item(&member_file, index));
                    }
                }
            }
        }
        for target in self.global_names(file) {
            if let Some(item) = self.target_item(&target) {
                items.push(item);
            }
        }
        for import in &file.imports {
            if let sol_syntax::ast::ImportKind::Whole(Some(alias)) = &import.kind {
                items.push(CompletionItem::simple(&alias.text, CompletionKind::Module));
            }
        }
        if let Some(kinds) = wanted_kinds {
            items.retain(|item| kinds.iter().any(|kind| kind_for(*kind) == item.kind));
        } else {
            items.extend(self.builtin_global_items(level));
            items.extend(keyword_items(level));
            items.extend(snippet_items(level));
        }
        let prefix = file.text[start..offset].to_string();
        if prefix.len() >= 2 && level != Level::TopLevel || prefix.len() >= 2 && wanted_kinds.is_some() {
            items.extend(self.auto_import_items(&file.path, &prefix));
        }
        dedupe(items)
    }

    fn builtin_global_items(&self, level: Level) -> Vec<CompletionItem> {
        if level == Level::TopLevel {
            return Vec::new();
        }
        let mut items = Vec::new();
        for (name, detail) in magic::MAGIC_GLOBALS {
            let mut item = CompletionItem::simple(name, CompletionKind::Module);
            item.detail = Some(detail.to_string());
            items.push(item);
        }
        for (name, signature, description) in magic::GLOBAL_FUNCTIONS {
            let kind = if name == "this" || name == "super" { CompletionKind::Keyword } else { CompletionKind::Function };
            let mut item = CompletionItem::simple(name, kind);
            item.detail = Some(signature.to_string());
            item.documentation = Some(description.to_string());
            items.push(item);
        }
        items
    }

    fn auto_import_items(&self, path: &Path, prefix: &str) -> Vec<CompletionItem> {
        self.import_candidates(path, prefix, false, 80)
            .into_iter()
            .map(|candidate| {
                let mut item = CompletionItem::simple(&candidate.name, kind_for(candidate.kind));
                item.detail = Some(format!("import from \"{}\"", candidate.from_text));
                item.sort_group = 9;
                item.extra_edits.push((candidate.offset, candidate.insert_text));
                item
            })
            .collect()
    }

    pub fn ty_at_expression(&self, path: &Path, offset: usize, expression_text: &str) -> Ty {
        let Some(file) = self.get(path) else { return Ty::Unknown };
        let Some(expression) = sol_syntax::parse_expression_text(expression_text) else { return Ty::Unknown };
        let captured = scope_at(self, &file, offset);
        Walker::with_captured(self, &file, captured).expression(&expression)
    }
}

fn dedupe(items: Vec<CompletionItem>) -> Vec<CompletionItem> {
    let mut seen = rustc_hash::FxHashSet::default();
    items.into_iter().filter(|item| seen.insert((item.label.clone(), item.kind as u8, item.extra_edits.len()))).collect()
}

fn pragma_items(statement: &str) -> Vec<CompletionItem> {
    let words: Vec<&str> = statement.split_whitespace().collect();
    let typing_kind = words.len() <= 1 || (words.len() == 2 && !statement.ends_with(' '));
    if typing_kind {
        return ["solidity", "abicoder v2", "experimental"]
            .iter()
            .map(|word| CompletionItem::simple(word, CompletionKind::Keyword))
            .collect();
    }
    KNOWN_VERSIONS
        .iter()
        .flat_map(|version| [format!("^{}", version), version.to_string()])
        .map(|text| CompletionItem::simple(&text, CompletionKind::Constant))
        .collect()
}
