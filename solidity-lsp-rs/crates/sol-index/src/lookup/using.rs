use super::types::{normal_basic_name, TypeContext};
use crate::file_data::FileData;
use crate::model::{Target, Ty};
use crate::Index;
use std::sync::Arc;

impl Index {
    pub fn using_targets(&self, file: &Arc<FileData>, contract: Option<&Target>, ty: &Ty, member: &str) -> Vec<Target> {
        let mut found = Vec::new();
        for (using_file, context) in self.using_sources(file, contract) {
            for using in &using_file.usings {
                let applies = match &using.for_type {
                    None => true,
                    Some(type_name) => ty_matches(&self.resolve_type(&context_for(&using_file, using.contract, self), type_name), ty),
                };
                if !applies {
                    continue;
                }
                let _ = &context;
                if !using.library.is_empty() {
                    for library in self.resolve_name_path(&using_file, &using.library) {
                        found.extend(self.find_members(&library, member));
                    }
                }
                for path in &using.functions {
                    if path.last().is_some_and(|name| name.text == member) {
                        found.extend(self.resolve_name_path(&using_file, path));
                    }
                }
            }
        }
        found
    }

    pub fn using_member_names(&self, file: &Arc<FileData>, contract: Option<&Target>, ty: &Ty) -> Vec<Target> {
        let mut found = Vec::new();
        for (using_file, _) in self.using_sources(file, contract) {
            for using in &using_file.usings {
                let applies = match &using.for_type {
                    None => true,
                    Some(type_name) => ty_matches(&self.resolve_type(&context_for(&using_file, using.contract, self), type_name), ty),
                };
                if !applies {
                    continue;
                }
                for library in self.resolve_name_path(&using_file, &using.library) {
                    for member in self.all_members(&library) {
                        if self.is_function(&member) {
                            found.push(member);
                        }
                    }
                }
                for path in &using.functions {
                    found.extend(self.resolve_name_path(&using_file, path));
                }
            }
        }
        found
    }

    fn using_sources(&self, file: &Arc<FileData>, contract: Option<&Target>) -> Vec<(Arc<FileData>, ())> {
        let mut sources = vec![(file.clone(), ())];
        if let Some(contract) = contract {
            for item in self.linearized(contract) {
                if let Some(other) = self.get(&item.file) {
                    if !sources.iter().any(|(existing, _)| existing.path == other.path) {
                        sources.push((other, ()));
                    }
                }
            }
        }
        sources
    }

    pub fn is_function(&self, target: &Target) -> bool {
        self.file_and_symbol(target).is_some_and(|(file, index)| file.symbols[index].kind.is_function_like())
    }
}

fn context_for(file: &Arc<FileData>, contract: Option<usize>, _index: &Index) -> TypeContext {
    TypeContext { file: file.path.clone(), contract: contract.map(|inner| file.target_of(inner)) }
}

pub fn ty_matches(wanted: &Ty, actual: &Ty) -> bool {
    match (wanted, actual) {
        (Ty::Basic(left), Ty::Basic(right)) => normal_basic_name(left) == normal_basic_name(right),
        (Ty::Array(left), Ty::Array(right)) => ty_matches(left, right),
        (Ty::Mapping(a, b), Ty::Mapping(c, d)) => ty_matches(a, c) && ty_matches(b, d),
        (Ty::Contract(left), Ty::Contract(right))
        | (Ty::Struct(left), Ty::Struct(right))
        | (Ty::Enum(left), Ty::Enum(right))
        | (Ty::UserType(left), Ty::UserType(right)) => left == right,
        (Ty::Unknown, _) | (_, Ty::Unknown) => false,
        _ => false,
    }
}
