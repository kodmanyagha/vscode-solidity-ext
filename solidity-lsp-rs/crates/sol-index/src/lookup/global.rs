use crate::file_data::FileData;
use crate::model::Target;
use crate::Index;
use rustc_hash::FxHashSet;
use sol_syntax::ast::ImportKind;
use std::path::Path;
use std::sync::Arc;

impl Index {
    pub fn lookup_global(&self, file: &Arc<FileData>, name: &str) -> Vec<Target> {
        let mut visited = FxHashSet::default();
        self.lookup_global_inner(file, name, &mut visited)
    }

    fn lookup_global_inner(
        &self,
        file: &Arc<FileData>,
        name: &str,
        visited: &mut FxHashSet<Arc<Path>>,
    ) -> Vec<Target> {
        if !visited.insert(file.path.clone()) {
            return Vec::new();
        }
        if let Some(indexes) = file.top_level.get(name) {
            return indexes.iter().map(|index| file.target_of(*index)).collect();
        }
        for import in &file.imports {
            let Some(other) = self.imported_file(&file.path, &import.path) else { continue };
            let found = match &import.kind {
                ImportKind::Names(names) => {
                    let wanted = names.iter().find(|item| item.alias.as_ref().unwrap_or(&item.name).text == name);
                    match wanted {
                        Some(item) => self.lookup_global_inner(&other, &item.name.text, &mut FxHashSet::default()),
                        None => Vec::new(),
                    }
                }
                ImportKind::Whole(None) => self.lookup_global_inner(&other, name, visited),
                ImportKind::Whole(Some(_)) => Vec::new(),
            };
            if !found.is_empty() {
                return found;
            }
        }
        Vec::new()
    }

    pub fn lookup_namespace(&self, file: &Arc<FileData>, name: &str) -> Option<Arc<FileData>> {
        for import in &file.imports {
            if let ImportKind::Whole(Some(alias)) = &import.kind {
                if alias.text == name {
                    return self.imported_file(&file.path, &import.path);
                }
            }
        }
        None
    }

    pub fn global_names(&self, file: &Arc<FileData>) -> Vec<Target> {
        let mut found = Vec::new();
        let mut visited = FxHashSet::default();
        self.collect_global_names(file, &mut visited, &mut found);
        found
    }

    fn collect_global_names(
        &self,
        file: &Arc<FileData>,
        visited: &mut FxHashSet<Arc<Path>>,
        found: &mut Vec<Target>,
    ) {
        if !visited.insert(file.path.clone()) {
            return;
        }
        let mut own: Vec<usize> = file.top_level.values().flatten().copied().collect();
        own.sort_unstable();
        found.extend(own.into_iter().map(|index| file.target_of(index)));
        for import in &file.imports {
            let Some(other) = self.imported_file(&file.path, &import.path) else { continue };
            match &import.kind {
                ImportKind::Whole(None) => self.collect_global_names(&other, visited, found),
                ImportKind::Names(names) => {
                    for item in names {
                        found.extend(self.lookup_global(&other, &item.name.text));
                    }
                }
                ImportKind::Whole(Some(_)) => {}
            }
        }
    }
}
