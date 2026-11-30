use crate::file_data::FileData;
use crate::model::Target;
use crate::Index;
use rustc_hash::FxHashSet;
use sol_syntax::ast::Name;
use std::sync::Arc;

impl Index {
    pub fn file_and_symbol(&self, target: &Target) -> Option<(Arc<FileData>, usize)> {
        let file = self.get(&target.file)?;
        let (index, _) = file.symbol_for(target)?;
        Some((file, index))
    }

    pub fn resolve_name_path(&self, file: &Arc<FileData>, path: &[Name]) -> Vec<Target> {
        let Some(first) = path.first() else { return Vec::new() };
        let mut current: Vec<Target>;
        let mut namespace = None;
        if let Some(other) = self.lookup_namespace(file, &first.text) {
            namespace = Some(other);
            current = Vec::new();
        } else {
            current = self.lookup_global(file, &first.text);
        }
        for part in &path[1..] {
            if let Some(other) = namespace.take() {
                current = self.lookup_global(&other, &part.text);
            } else if let Some(target) = current.first().cloned() {
                current = self.find_members(&target, &part.text);
            } else {
                return Vec::new();
            }
        }
        current
    }

    pub fn direct_bases(&self, contract: &Target) -> Vec<Target> {
        let Some((file, index)) = self.file_and_symbol(contract) else { return Vec::new() };
        let mut result = Vec::new();
        for path in &file.symbols[index].bases {
            if let Some(target) = self.resolve_name_path(&file, path).into_iter().next() {
                result.push(target);
            }
        }
        result
    }

    pub fn linearized(&self, contract: &Target) -> Vec<Target> {
        let mut order = Vec::new();
        let mut seen = FxHashSet::default();
        self.collect_linearized(contract, &mut order, &mut seen);
        order
    }

    fn collect_linearized(&self, contract: &Target, order: &mut Vec<Target>, seen: &mut FxHashSet<Target>) {
        if !seen.insert(contract.clone()) {
            return;
        }
        order.push(contract.clone());
        for base in self.direct_bases(contract).iter().rev() {
            self.collect_linearized(base, order, seen);
        }
    }

    pub fn find_members(&self, contract: &Target, name: &str) -> Vec<Target> {
        for item in self.linearized(contract) {
            let Some((file, index)) = self.file_and_symbol(&item) else { continue };
            if !file.symbols[index].kind.is_contract_like() {
                if file.symbols[index].kind == crate::model::SymbolKind::Enum {
                    let found: Vec<Target> =
                        file.member_indexes(index, name).into_iter().map(|inner| file.target_of(inner)).collect();
                    if !found.is_empty() {
                        return found;
                    }
                }
                continue;
            }
            let found: Vec<Target> =
                file.member_indexes(index, name).into_iter().map(|inner| file.target_of(inner)).collect();
            if !found.is_empty() {
                return found;
            }
        }
        if let Some((file, index)) = self.file_and_symbol(contract) {
            if !file.symbols[index].kind.is_contract_like() {
                return file.member_indexes(index, name).into_iter().map(|inner| file.target_of(inner)).collect();
            }
        }
        Vec::new()
    }

    pub fn all_members(&self, contract: &Target) -> Vec<Target> {
        let mut found = Vec::new();
        let mut names = FxHashSet::default();
        for (position, item) in self.linearized(contract).iter().enumerate() {
            let Some((file, index)) = self.file_and_symbol(item) else { continue };
            for inner in file.all_members(index) {
                let symbol = &file.symbols[inner];
                if position > 0 && symbol.visibility.as_deref() == Some("private") {
                    continue;
                }
                let key = format!("{}:{}", symbol.name, symbol.parameters.len());
                if names.insert(key) {
                    found.push(file.target_of(inner));
                }
            }
        }
        found
    }
}
