use super::natspec::doc_to_markdown;
use super::signature_text::{hex_of, keccak, header_text};
use crate::analyze::UseKind;
use crate::lookup::magic;
use crate::model::SymbolKind;
use crate::Index;
use sol_syntax::Span;
use std::path::Path;

pub struct HoverInfo {
    pub span: Span,
    pub markdown: String,
}

impl Index {
    pub fn hover(&self, path: &Path, offset: usize) -> Option<HoverInfo> {
        let analysis = self.analysis(path)?;
        let found = analysis.use_at(offset)?.clone();
        let Some(target) = found.target.clone() else {
            return self.builtin_hover(path, found.span);
        };
        if found.kind == UseKind::ImportPath {
            let markdown = format!("**File**\n\n`{}`", target.file.display());
            return Some(HoverInfo { span: found.span, markdown });
        }
        let (file, index) = self.file_and_symbol(&target)?;
        let symbol = &file.symbols[index];
        let mut parts = vec![format!("```solidity\n{}\n```", self.declaration_text(&file, index))];
        if let Some(signature) = self.canonical_signature(&target) {
            let hash = keccak(&signature);
            match symbol.kind {
                SymbolKind::Event => parts.push(format!("topic: `0x{}`", hex_of(&hash))),
                _ => parts.push(format!("selector: `0x{}`", hex_of(&hash[..4]))),
            }
        }
        if let Some(raw) = file.doc_text(symbol) {
            let markdown = doc_to_markdown(&raw);
            if !markdown.is_empty() {
                parts.push(markdown);
            }
        }
        parts.push(self.origin_text(&file, index));
        Some(HoverInfo { span: found.span, markdown: parts.join("\n\n") })
    }

    fn origin_text(&self, file: &crate::file_data::FileData, index: usize) -> String {
        let symbol = &file.symbols[index];
        let file_name = file.path.file_name().and_then(|name| name.to_str()).unwrap_or("");
        match symbol.parent.map(|parent| &file.symbols[parent]) {
            Some(parent) => format!("*{} in {}* · `{}`", kind_title(symbol.kind), parent.name, file_name),
            None => format!("*{}* · `{}`", kind_title(symbol.kind), file_name),
        }
    }

    pub fn declaration_text(&self, file: &crate::file_data::FileData, index: usize) -> String {
        let symbol = &file.symbols[index];
        match symbol.kind {
            SymbolKind::Struct => {
                let fields: Vec<String> = file
                    .all_members(index)
                    .into_iter()
                    .map(|field| format!("    {};", header_text(file, &file.symbols[field])))
                    .collect();
                format!("struct {} {{\n{}\n}}", symbol.name, fields.join("\n"))
            }
            SymbolKind::Enum => {
                let values: Vec<String> =
                    file.all_members(index).into_iter().map(|member| file.symbols[member].name.clone()).collect();
                format!("enum {} {{ {} }}", symbol.name, values.join(", "))
            }
            SymbolKind::EnumMember => match symbol.parent {
                Some(parent) => format!("{}.{}", file.symbols[parent].name, symbol.name),
                None => symbol.name.clone(),
            },
            _ => header_text(file, symbol),
        }
    }

    fn builtin_hover(&self, path: &Path, span: Span) -> Option<HoverInfo> {
        let file = self.get(path)?;
        let word = span.text(&file.text);
        for (name, signature, description) in magic::GLOBAL_FUNCTIONS {
            if name == word {
                let markdown = format!("```solidity\n{}\n```\n\n{}", signature, description);
                return Some(HoverInfo { span, markdown });
            }
        }
        None
    }
}

pub fn kind_title(kind: SymbolKind) -> &'static str {
    match kind {
        SymbolKind::Contract => "contract",
        SymbolKind::Interface => "interface",
        SymbolKind::Library => "library",
        SymbolKind::Function => "function",
        SymbolKind::Modifier => "modifier",
        SymbolKind::Constructor => "constructor",
        SymbolKind::Fallback => "fallback",
        SymbolKind::Receive => "receive",
        SymbolKind::Event => "event",
        SymbolKind::Error => "error",
        SymbolKind::Struct => "struct",
        SymbolKind::Enum => "enum",
        SymbolKind::EnumMember => "enum value",
        SymbolKind::Field => "field",
        SymbolKind::StateVariable => "state variable",
        SymbolKind::Constant => "constant",
        SymbolKind::LocalVariable => "local variable",
        SymbolKind::Parameter => "parameter",
        SymbolKind::UserType => "user type",
    }
}
