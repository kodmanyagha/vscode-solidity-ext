mod detectors;
mod finding;
mod helpers;

pub use finding::{Finding, Level};

use crate::queries::is_library_path;
use crate::Index;
use std::path::Path;

impl Index {
    pub fn audit(&self, path: &Path) -> Vec<Finding> {
        if is_library_path(path) {
            return Vec::new();
        }
        let (Some(file), Some(analysis)) = (self.get(path), self.analysis(path)) else { return Vec::new() };
        detectors::run_all(self, &file, &analysis)
    }
}
