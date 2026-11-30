use super::location::Location;
use crate::analyze::UseKind;
use crate::model::{Target, Ty};
use crate::Index;
use sol_syntax::Span;
use std::path::Path;

impl Index {
    pub fn target_location(&self, target: &Target) -> Option<Location> {
        if target.name_start == 0 && self.get(&target.file).is_some_and(|file| file.symbol_for(target).is_none()) {
            return Some(Location { path: target.file.clone(), span: Span::default() });
        }
        let (file, index) = self.file_and_symbol(target)?;
        Some(Location { path: file.path.clone(), span: file.symbols[index].name_span })
    }

    pub fn target_at(&self, path: &Path, offset: usize) -> Option<(Target, UseKind, Span)> {
        let analysis = self.analysis(path)?;
        let found = analysis.use_at(offset)?;
        Some((found.target.clone()?, found.kind, found.span))
    }

    pub fn definition(&self, path: &Path, offset: usize) -> Vec<Location> {
        let Some((target, _, _)) = self.target_at(path, offset) else { return Vec::new() };
        self.target_location(&target).into_iter().collect()
    }

    pub fn type_definition(&self, path: &Path, offset: usize) -> Vec<Location> {
        let Some((target, kind, _)) = self.target_at(path, offset) else { return Vec::new() };
        if kind == UseKind::ImportPath {
            return Vec::new();
        }
        let mut ty = self.ty_of_target(&target);
        loop {
            match ty {
                Ty::Mapping(_, value) => ty = *value,
                Ty::Array(inner) => ty = *inner,
                Ty::Contract(found) | Ty::Struct(found) | Ty::Enum(found) | Ty::UserType(found) | Ty::TypeOf(found) => {
                    return self.target_location(&found).into_iter().collect();
                }
                _ => return Vec::new(),
            }
        }
    }

    pub fn implementations(&self, path: &Path, offset: usize) -> Vec<Location> {
        let Some((target, _, _)) = self.target_at(path, offset) else { return Vec::new() };
        let Some((file, index)) = self.file_and_symbol(&target) else { return Vec::new() };
        let symbol = &file.symbols[index];
        let mut found = Vec::new();
        for other in self.loaded_files() {
            for contract_index in other.contract_indexes() {
                let contract = other.target_of(contract_index);
                if contract == target {
                    continue;
                }
                let order = self.linearized(&contract);
                if symbol.kind.is_contract_like() {
                    if order.contains(&target) {
                        found.extend(self.target_location(&contract));
                    }
                } else if let Some(parent) = symbol.parent {
                    let owner = file.target_of(parent);
                    if order.contains(&owner) {
                        for member in other.member_indexes(contract_index, &symbol.name) {
                            found.extend(self.target_location(&other.target_of(member)));
                        }
                    }
                }
            }
        }
        found
    }
}
