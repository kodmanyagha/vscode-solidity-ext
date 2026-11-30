use crate::file_data::FileData;
use crate::model::{SymbolKind, Target, Ty};
use crate::Index;
use sol_syntax::ast::{Name, TypeName};
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone)]
pub struct TypeContext {
    pub file: Arc<Path>,
    pub contract: Option<Target>,
}

pub enum PathPart {
    Targets(Vec<Target>),
    Namespace(Arc<FileData>),
    Nothing,
}

impl Index {
    pub fn context_of_symbol(&self, file: &Arc<FileData>, symbol_index: usize) -> TypeContext {
        let mut current = Some(symbol_index);
        while let Some(index) = current {
            if file.symbols[index].kind.is_contract_like() {
                return TypeContext { file: file.path.clone(), contract: Some(file.target_of(index)) };
            }
            current = file.symbols[index].parent;
        }
        TypeContext { file: file.path.clone(), contract: None }
    }

    pub fn ty_from_target(&self, target: Target) -> Ty {
        let Some((file, index)) = self.file_and_symbol(&target) else { return Ty::Unknown };
        match file.symbols[index].kind {
            SymbolKind::Contract | SymbolKind::Interface | SymbolKind::Library => Ty::Contract(target),
            SymbolKind::Struct => Ty::Struct(target),
            SymbolKind::Enum => Ty::Enum(target),
            SymbolKind::UserType => Ty::UserType(target),
            _ => Ty::Unknown,
        }
    }

    pub fn resolve_path_parts(&self, context: &TypeContext, parts: &[Name]) -> Vec<PathPart> {
        let mut result = Vec::new();
        let Some(file) = self.get(&context.file) else { return result };
        let Some(first) = parts.first() else { return result };
        let mut current = PathPart::Nothing;
        if let Some(contract) = &context.contract {
            let found = self.find_members(contract, &first.text);
            if !found.is_empty() {
                current = PathPart::Targets(found);
            }
        }
        if matches!(current, PathPart::Nothing) {
            let found = self.lookup_global(&file, &first.text);
            if !found.is_empty() {
                current = PathPart::Targets(found);
            } else if let Some(other) = self.lookup_namespace(&file, &first.text) {
                current = PathPart::Namespace(other);
            }
        }
        for part in &parts[1..] {
            let next = match &current {
                PathPart::Targets(found) => match found.first() {
                    Some(target) => PathPart::Targets(self.find_members(target, &part.text)),
                    None => PathPart::Nothing,
                },
                PathPart::Namespace(other) => PathPart::Targets(self.lookup_global(other, &part.text)),
                PathPart::Nothing => PathPart::Nothing,
            };
            result.push(std::mem::replace(&mut current, next));
        }
        result.push(current);
        result
    }

    pub fn resolve_type(&self, context: &TypeContext, type_name: &TypeName) -> Ty {
        match type_name {
            TypeName::Basic(name) => Ty::Basic(normal_basic_name(&name.text)),
            TypeName::Path(parts) => {
                let resolved = self.resolve_path_parts(context, parts);
                match resolved.into_iter().last() {
                    Some(PathPart::Targets(found)) => {
                        found.into_iter().next().map(|target| self.ty_from_target(target)).unwrap_or(Ty::Unknown)
                    }
                    _ => Ty::Unknown,
                }
            }
            TypeName::Mapping { key, value, .. } => Ty::Mapping(
                Box::new(self.resolve_type(context, key)),
                Box::new(self.resolve_type(context, value)),
            ),
            TypeName::Array { base, .. } => Ty::Array(Box::new(self.resolve_type(context, base))),
            TypeName::Function { .. } => Ty::basic("function"),
            TypeName::Missing(_) => Ty::Unknown,
        }
    }

    pub fn ty_of_target(&self, target: &Target) -> Ty {
        let Some((file, index)) = self.file_and_symbol(target) else { return Ty::Unknown };
        let symbol = &file.symbols[index];
        match symbol.kind {
            kind if kind.is_type() => Ty::TypeOf(target.clone()),
            kind if kind.is_function_like() => Ty::Function(target.clone()),
            SymbolKind::Event | SymbolKind::Error => Ty::Function(target.clone()),
            SymbolKind::EnumMember => match symbol.parent {
                Some(parent) => Ty::Enum(file.target_of(parent)),
                None => Ty::Unknown,
            },
            _ => match &symbol.type_name {
                Some(type_name) => {
                    let context = self.context_of_symbol(&file, index);
                    self.resolve_type(&context, type_name)
                }
                None => Ty::Unknown,
            },
        }
    }

    pub fn return_ty_of(&self, target: &Target) -> Ty {
        let Some((file, index)) = self.file_and_symbol(target) else { return Ty::Unknown };
        let symbol = &file.symbols[index];
        if symbol.kind == SymbolKind::StateVariable || symbol.kind == SymbolKind::Constant {
            return self.public_getter_ty(&file, index);
        }
        if symbol.returns.len() != 1 {
            return Ty::Unknown;
        }
        let context = self.context_of_symbol(&file, index);
        self.resolve_type(&context, &symbol.returns[0])
    }

    fn public_getter_ty(&self, file: &Arc<FileData>, index: usize) -> Ty {
        let context = self.context_of_symbol(file, index);
        let Some(type_name) = &file.symbols[index].type_name else { return Ty::Unknown };
        let mut ty = self.resolve_type(&context, type_name);
        loop {
            match ty {
                Ty::Mapping(_, value) => ty = *value,
                Ty::Array(inner) => ty = *inner,
                other => return other,
            }
        }
    }
}

pub fn normal_basic_name(name: &str) -> String {
    match name {
        "uint" => "uint256".to_string(),
        "int" => "int256".to_string(),
        "byte" => "bytes1".to_string(),
        "ufixed" => "ufixed128x18".to_string(),
        "fixed" => "fixed128x18".to_string(),
        other => other.to_string(),
    }
}
