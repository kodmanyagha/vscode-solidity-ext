use crate::file_data::FileData;
use crate::model::{Symbol, SymbolKind, Target, Ty};
use crate::lookup::TypeContext;
use crate::Index;
use sol_syntax::ast::TypeName;
use tiny_keccak::{Hasher, Keccak};

pub fn keccak(text: &str) -> [u8; 32] {
    let mut hasher = Keccak::v256();
    hasher.update(text.as_bytes());
    let mut output = [0u8; 32];
    hasher.finalize(&mut output);
    output
}

pub fn hex_of(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{:02x}", byte)).collect()
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<&str>>().join(" ")
}

pub fn header_text(file: &FileData, symbol: &Symbol) -> String {
    let text = symbol.span.text(&file.text);
    match symbol.kind {
        SymbolKind::StateVariable | SymbolKind::Constant | SymbolKind::LocalVariable | SymbolKind::Parameter | SymbolKind::Field => {
            let end = text.find(['=', ';']).unwrap_or(text.len());
            collapse_whitespace(&text[..end])
        }
        SymbolKind::Event | SymbolKind::Error | SymbolKind::UserType => {
            let end = text.find(';').unwrap_or(text.len());
            collapse_whitespace(&text[..end])
        }
        SymbolKind::EnumMember => symbol.name.clone(),
        _ => {
            let end = text.find(['{', ';']).unwrap_or(text.len());
            collapse_whitespace(&text[..end])
        }
    }
}

impl Index {
    pub fn canonical_type(&self, context: &TypeContext, type_name: &TypeName, depth: usize) -> String {
        match type_name {
            TypeName::Array { base, length, .. } => {
                let inner = self.canonical_type(context, base, depth);
                let size = length
                    .as_ref()
                    .map(|expression| {
                        let file = self.get(&context.file);
                        file.map(|file| expression.span().text(&file.text).to_string()).unwrap_or_default()
                    })
                    .unwrap_or_default();
                format!("{}[{}]", inner, size)
            }
            TypeName::Mapping { .. } => "mapping".to_string(),
            TypeName::Function { .. } => "function".to_string(),
            TypeName::Missing(_) => String::new(),
            other => self.canonical_ty(&self.resolve_type(context, other), depth),
        }
    }

    fn canonical_ty(&self, ty: &Ty, depth: usize) -> String {
        match ty {
            Ty::Basic(name) => name.clone(),
            Ty::Contract(_) => "address".to_string(),
            Ty::Enum(_) => "uint8".to_string(),
            Ty::Array(inner) => format!("{}[]", self.canonical_ty(inner, depth)),
            Ty::UserType(target) => {
                let Some((file, index)) = self.file_and_symbol(target) else { return String::new() };
                let context = self.context_of_symbol(&file, index);
                match &file.symbols[index].type_name {
                    Some(type_name) => self.canonical_type(&context, type_name, depth),
                    None => String::new(),
                }
            }
            Ty::Struct(target) => {
                if depth > 5 {
                    return "()".to_string();
                }
                let Some((file, index)) = self.file_and_symbol(target) else { return "()".to_string() };
                let context = self.context_of_symbol(&file, index);
                let fields: Vec<String> = file
                    .all_members(index)
                    .into_iter()
                    .filter_map(|field| file.symbols[field].type_name.as_ref())
                    .map(|type_name| self.canonical_type(&context, type_name, depth + 1))
                    .collect();
                format!("({})", fields.join(","))
            }
            _ => String::new(),
        }
    }

    pub fn canonical_signature(&self, target: &Target) -> Option<String> {
        let (file, index) = self.file_and_symbol(target)?;
        let symbol = &file.symbols[index];
        if !matches!(symbol.kind, SymbolKind::Function | SymbolKind::Event | SymbolKind::Error) {
            return None;
        }
        let context = self.context_of_symbol(&file, index);
        let types = self.parameter_type_names(&file, index);
        let parts: Vec<String> = types.iter().map(|type_name| self.canonical_type(&context, type_name, 0)).collect();
        Some(format!("{}({})", symbol.name, parts.join(",")))
    }

    fn parameter_type_names(&self, file: &FileData, index: usize) -> Vec<TypeName> {
        let symbol = &file.symbols[index];
        let mut types = Vec::new();
        for item in &file.syntax_parameters(symbol) {
            types.push(item.clone());
        }
        types
    }
}

impl FileData {
    pub fn syntax_parameters(&self, symbol: &Symbol) -> Vec<TypeName> {
        use sol_syntax::ast::Item;
        fn search(items: &[Item], start: u32) -> Option<Vec<TypeName>> {
            for item in items {
                match item {
                    Item::Function(function) if function.span.start == start => {
                        return Some(function.parameters.iter().map(|item| item.type_name.clone()).collect());
                    }
                    Item::Event(event) if event.span.start == start => {
                        return Some(event.parameters.iter().map(|item| item.type_name.clone()).collect());
                    }
                    Item::Error(error) if error.span.start == start => {
                        return Some(error.parameters.iter().map(|item| item.type_name.clone()).collect());
                    }
                    Item::Contract(contract) => {
                        if let Some(found) = search(&contract.members, start) {
                            return Some(found);
                        }
                    }
                    _ => {}
                }
            }
            None
        }
        search(&self.syntax.items, symbol.span.start).unwrap_or_default()
    }
}
