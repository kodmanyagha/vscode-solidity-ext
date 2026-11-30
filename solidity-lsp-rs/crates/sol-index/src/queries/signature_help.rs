use super::completion::chain_start;
use super::natspec::doc_to_markdown;
use crate::analyze::{scope_at, Walker};
use crate::model::{SymbolKind, Ty};
use crate::Index;
use std::path::Path;

pub struct SignatureInfo {
    pub label: String,
    pub parameters: Vec<(u32, u32)>,
    pub active: usize,
    pub documentation: Option<String>,
}

fn open_call(text: &str, offset: usize) -> Option<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    let mut commas = 0usize;
    let mut index = offset.min(bytes.len());
    while index > 0 {
        index -= 1;
        match bytes[index] {
            b')' | b']' | b'}' => depth += 1,
            b'(' | b'[' | b'{' => {
                if depth == 0 {
                    return if bytes[index] == b'(' { Some((index, commas)) } else { None };
                }
                depth -= 1;
            }
            b',' if depth == 0 => commas += 1,
            b';' => return None,
            _ => {}
        }
    }
    None
}

impl Index {
    pub fn signature_help(&self, path: &Path, offset: usize) -> Option<SignatureInfo> {
        let file = self.get(path)?;
        let (paren, commas) = open_call(&file.text, offset)?;
        let start = chain_start(&file.text, paren)?;
        let callee = sol_syntax::parse_expression_text(file.text[start..paren].trim())?;
        let captured = scope_at(self, &file, offset);
        let mut walker = Walker::with_captured(self, &file, captured);
        let ty = walker.expression_with(&callee, Some(commas + 1));
        let target = match ty {
            Ty::Function(target) => target,
            Ty::TypeOf(target) => target,
            _ => return None,
        };
        let (target_file, index) = self.file_and_symbol(&target)?;
        let symbol = &target_file.symbols[index];
        let parameters: Vec<String> = if symbol.kind == SymbolKind::Struct {
            target_file
                .all_members(index)
                .into_iter()
                .map(|field| {
                    let member = &target_file.symbols[field];
                    let type_text = member.type_name.as_ref().map(|item| item.span().text(&target_file.text)).unwrap_or("");
                    format!("{} {}", type_text, member.name)
                })
                .collect()
        } else if symbol.kind.is_function_like() || matches!(symbol.kind, SymbolKind::Event | SymbolKind::Error) {
            symbol
                .parameters
                .iter()
                .map(|item| match &item.name {
                    Some(name) => format!("{} {}", item.type_text, name),
                    None => item.type_text.clone(),
                })
                .collect()
        } else {
            return None;
        };
        let mut label = format!("{}(", symbol.name);
        let mut ranges = Vec::new();
        for (position, parameter) in parameters.iter().enumerate() {
            if position > 0 {
                label.push_str(", ");
            }
            let from = label.chars().count() as u32;
            label.push_str(parameter);
            ranges.push((from, label.chars().count() as u32));
        }
        label.push(')');
        if let Some(mutability) = &symbol.mutability {
            label.push_str(&format!(" {}", mutability));
        }
        if !symbol.returns.is_empty() {
            let returns: Vec<&str> = symbol.returns.iter().map(|item| item.span().text(&target_file.text)).collect();
            label.push_str(&format!(" returns ({})", returns.join(", ")));
        }
        let documentation = target_file.doc_text(symbol).map(|raw| doc_to_markdown(&raw)).filter(|text| !text.is_empty());
        Some(SignatureInfo { label, parameters: ranges, active: commas, documentation })
    }
}
