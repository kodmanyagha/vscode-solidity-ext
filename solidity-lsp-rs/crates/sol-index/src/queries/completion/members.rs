use super::item::{CompletionItem, CompletionKind};
use crate::file_data::FileData;
use crate::lookup::magic;
use crate::model::{SymbolKind, Target, Ty};
use crate::queries::natspec::doc_to_markdown;
use crate::queries::signature_text::header_text;
use crate::Index;
use std::sync::Arc;

pub fn kind_for(kind: SymbolKind) -> CompletionKind {
    match kind {
        SymbolKind::Contract => CompletionKind::Contract,
        SymbolKind::Interface => CompletionKind::Interface,
        SymbolKind::Library => CompletionKind::Library,
        SymbolKind::Function | SymbolKind::Constructor | SymbolKind::Fallback | SymbolKind::Receive => CompletionKind::Function,
        SymbolKind::Modifier => CompletionKind::Modifier,
        SymbolKind::Event => CompletionKind::Event,
        SymbolKind::Error => CompletionKind::Error,
        SymbolKind::Struct | SymbolKind::UserType => CompletionKind::Struct,
        SymbolKind::Enum => CompletionKind::Enum,
        SymbolKind::EnumMember => CompletionKind::EnumMember,
        SymbolKind::Field => CompletionKind::Field,
        SymbolKind::StateVariable => CompletionKind::Property,
        SymbolKind::Constant => CompletionKind::Constant,
        SymbolKind::LocalVariable | SymbolKind::Parameter => CompletionKind::Variable,
    }
}

impl Index {
    pub fn target_item(&self, target: &Target) -> Option<CompletionItem> {
        let (file, index) = self.file_and_symbol(target)?;
        Some(self.symbol_item(&file, index))
    }

    pub fn symbol_item(&self, file: &Arc<FileData>, index: usize) -> CompletionItem {
        let symbol = &file.symbols[index];
        let mut item = CompletionItem::simple(&symbol.name, kind_for(symbol.kind));
        item.detail = Some(header_text(file, symbol));
        item.documentation = file.doc_text(symbol).map(|raw| doc_to_markdown(&raw)).filter(|text| !text.is_empty());
        let takes_arguments = symbol.kind == SymbolKind::Function || symbol.kind == SymbolKind::Event || symbol.kind == SymbolKind::Error;
        if takes_arguments {
            let placeholders: Vec<String> = symbol
                .parameters
                .iter()
                .enumerate()
                .map(|(position, parameter)| {
                    format!("${{{}:{}}}", position + 1, parameter.name.clone().unwrap_or_else(|| "value".to_string()))
                })
                .collect();
            item.insert_text = Some(format!("{}({})", symbol.name, placeholders.join(", ")));
            item.is_snippet = !placeholders.is_empty();
            if placeholders.is_empty() {
                item.insert_text = Some(format!("{}()", symbol.name));
            }
        }
        item.sort_group = match symbol.kind {
            SymbolKind::LocalVariable | SymbolKind::Parameter => 1,
            SymbolKind::StateVariable | SymbolKind::Constant | SymbolKind::Function => 2,
            _ => 3,
        };
        item
    }

    fn builtin_items(&self, entries: Vec<(String, Ty)>) -> Vec<CompletionItem> {
        entries
            .into_iter()
            .map(|(name, ty)| {
                let kind = if matches!(ty, Ty::Magic(_)) { CompletionKind::Function } else { CompletionKind::Property };
                let mut item = CompletionItem::simple(&name, kind);
                if kind == CompletionKind::Function {
                    item.insert_text = Some(format!("{}($1)", name));
                    item.is_snippet = true;
                }
                if let Ty::Basic(type_name) = &ty {
                    item.detail = Some(type_name.clone());
                }
                item
            })
            .collect()
    }

    pub fn member_items(&self, file: &Arc<FileData>, current: Option<&Target>, ty: &Ty) -> Vec<CompletionItem> {
        let mut items = Vec::new();
        match ty {
            Ty::Namespace(target) => {
                if let Some(other) = self.get(&target.file) {
                    for target in self.global_names(&other) {
                        items.extend(self.target_item(&target));
                    }
                }
            }
            Ty::TypeOf(target) => {
                for member in self.all_members(target) {
                    let Some((member_file, index)) = self.file_and_symbol(&member) else { continue };
                    let kind = member_file.symbols[index].kind;
                    let is_static = kind.is_type()
                        || kind == SymbolKind::Constant
                        || kind == SymbolKind::EnumMember
                        || kind == SymbolKind::Event
                        || kind == SymbolKind::Error
                        || kind == SymbolKind::Function;
                    if is_static {
                        items.push(self.symbol_item(&member_file, index));
                    }
                }
            }
            Ty::Contract(target) => {
                let is_own = current.is_some_and(|contract| self.linearized(contract).contains(target));
                for member in self.all_members(target) {
                    let Some((member_file, index)) = self.file_and_symbol(&member) else { continue };
                    let symbol = &member_file.symbols[index];
                    let callable = matches!(symbol.kind, SymbolKind::Function | SymbolKind::StateVariable | SymbolKind::Constant);
                    let visible = is_own || !matches!(symbol.visibility.as_deref(), Some("private") | Some("internal"));
                    if callable && visible {
                        items.push(self.symbol_item(&member_file, index));
                    }
                }
                items.extend(self.builtin_items(magic::basic_members("address")));
                items.extend(self.using_items(file, current, ty));
            }
            Ty::Struct(target) => {
                for member in self.all_members(target) {
                    items.extend(self.target_item(&member));
                }
            }
            Ty::Basic(name) => {
                let base = if name.starts_with("bytes") && name != "bytes" { "bytes32" } else { name.as_str() };
                items.extend(self.builtin_items(magic::basic_members(base)));
                items.extend(self.using_items(file, current, ty));
            }
            Ty::Array(_) => {
                items.extend(self.builtin_items(magic::array_members()));
                items.extend(self.using_items(file, current, ty));
            }
            Ty::Mapping(_, _) | Ty::UserType(_) => items.extend(self.using_items(file, current, ty)),
            Ty::Function(_) => items.extend(self.builtin_items(magic::function_members())),
            Ty::Magic("typeinfo") => {
                items.extend(self.builtin_items(magic::type_info_members(true)));
                items.extend(self.builtin_items(magic::type_info_members(false)));
            }
            Ty::Magic(name) => items.extend(self.builtin_items(magic::magic_members(name))),
            _ => {}
        }
        items
    }

    fn using_items(&self, file: &Arc<FileData>, current: Option<&Target>, ty: &Ty) -> Vec<CompletionItem> {
        self.using_member_names(file, current, ty)
            .iter()
            .filter_map(|target| self.target_item(target))
            .collect()
    }
}
