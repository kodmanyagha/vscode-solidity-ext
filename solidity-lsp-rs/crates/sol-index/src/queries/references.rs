use super::location::Location;
use crate::analyze::UseKind;
use crate::model::Target;
use crate::Index;
use rustc_hash::FxHashMap;
use std::path::Path;
use std::sync::Arc;

impl Index {
    pub fn name_of_target(&self, target: &Target) -> Option<String> {
        let (file, index) = self.file_and_symbol(target)?;
        Some(file.symbols[index].name.clone())
    }

    pub fn references_to(&self, target: &Target, include_declaration: bool) -> Vec<Location> {
        let Some(name) = self.name_of_target(target) else { return Vec::new() };
        let mut found = Vec::new();
        for file in self.loaded_files() {
            if !file.text.contains(&name) {
                continue;
            }
            let Some(analysis) = self.analysis(&file.path) else { continue };
            for item in &analysis.uses {
                if item.target.as_ref() != Some(target) || item.kind == UseKind::ImportPath {
                    continue;
                }
                if item.kind == UseKind::Declaration && !include_declaration {
                    continue;
                }
                found.push(Location { path: file.path.clone(), span: item.span });
            }
        }
        found
    }

    pub fn references(&self, path: &Path, offset: usize, include_declaration: bool) -> Vec<Location> {
        let Some((target, kind, _)) = self.target_at(path, offset) else { return Vec::new() };
        if kind == UseKind::ImportPath {
            return Vec::new();
        }
        self.references_to(&target, include_declaration)
    }

    pub fn highlights(&self, path: &Path, offset: usize) -> Vec<(sol_syntax::Span, bool)> {
        let Some((target, _, _)) = self.target_at(path, offset) else { return Vec::new() };
        let Some(analysis) = self.analysis(path) else { return Vec::new() };
        analysis
            .uses
            .iter()
            .filter(|item| item.target.as_ref() == Some(&target) && item.kind != UseKind::ImportPath)
            .map(|item| (item.span, item.kind == UseKind::Declaration))
            .collect()
    }

    pub fn reference_counts(&self) -> Arc<FxHashMap<Target, usize>> {
        let mut counts: FxHashMap<Target, usize> = FxHashMap::default();
        for file in self.loaded_files() {
            if super::is_library_path(&file.path) {
                continue;
            }
            let Some(analysis) = self.analysis(&file.path) else { continue };
            for item in &analysis.uses {
                if item.kind == UseKind::Reference {
                    if let Some(target) = &item.target {
                        *counts.entry(target.clone()).or_default() += 1;
                    }
                }
            }
        }
        Arc::new(counts)
    }
}
