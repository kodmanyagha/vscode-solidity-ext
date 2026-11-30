use crate::analyze::Analysis;
use crate::file_data::FileData;
use ignore::WalkBuilder;
use parking_lot::{Mutex, RwLock};
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use sol_project::resolver::resolve_import;
use sol_project::ProjectSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

type ImportKey = (Arc<Path>, String);
type CachedAnalysis = (u64, Arc<Analysis>);

pub struct Index {
    pub projects: Arc<ProjectSet>,
    files: RwLock<FxHashMap<Arc<Path>, Arc<FileData>>>,
    open_files: RwLock<FxHashSet<Arc<Path>>>,
    import_cache: Mutex<FxHashMap<ImportKey, Option<Arc<Path>>>>,
    analyses: Mutex<FxHashMap<Arc<Path>, CachedAnalysis>>,
    generation: AtomicU64,
}

impl Index {
    pub fn new(projects: Arc<ProjectSet>) -> Index {
        Index {
            projects,
            files: RwLock::new(FxHashMap::default()),
            open_files: RwLock::new(FxHashSet::default()),
            import_cache: Mutex::new(FxHashMap::default()),
            analyses: Mutex::new(FxHashMap::default()),
            generation: AtomicU64::new(1),
        }
    }

    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::SeqCst)
    }

    fn bump(&self) {
        self.generation.fetch_add(1, Ordering::SeqCst);
    }

    pub fn set_text(&self, path: &Path, text: &str) -> Arc<FileData> {
        let key: Arc<Path> = Arc::from(path);
        let data = Arc::new(FileData::new(key.clone(), Arc::from(text)));
        self.files.write().insert(key.clone(), data.clone());
        self.open_files.write().insert(key);
        self.bump();
        data
    }

    pub fn close(&self, path: &Path) {
        self.open_files.write().remove(path);
        self.files.write().remove(path);
        self.bump();
    }

    pub fn is_open(&self, path: &Path) -> bool {
        self.open_files.read().contains(path)
    }

    pub fn get(&self, path: &Path) -> Option<Arc<FileData>> {
        if let Some(found) = self.files.read().get(path) {
            return Some(found.clone());
        }
        let text = std::fs::read_to_string(path).ok()?;
        let key: Arc<Path> = Arc::from(path);
        let data = Arc::new(FileData::new(key.clone(), Arc::from(text)));
        self.files.write().insert(key, data.clone());
        Some(data)
    }

    pub fn reload_from_disk(&self, path: &Path) {
        if self.is_open(path) {
            return;
        }
        self.files.write().remove(path);
        self.bump();
    }

    pub fn clear_import_cache(&self) {
        self.import_cache.lock().clear();
        self.bump();
    }

    pub fn loaded_files(&self) -> Vec<Arc<FileData>> {
        self.files.read().values().cloned().collect()
    }

    pub fn resolve_import_path(&self, from: &Path, import_path: &str) -> Option<Arc<Path>> {
        let key: ImportKey = (Arc::from(from), import_path.to_string());
        if let Some(found) = self.import_cache.lock().get(&key) {
            return found.clone();
        }
        let project = self.projects.project_for_file(from);
        let resolved = resolve_import(&project, from, import_path).map(|path| Arc::from(path.as_path()));
        self.import_cache.lock().insert(key, resolved.clone());
        resolved
    }

    pub fn imported_file(&self, from: &Path, import_path: &str) -> Option<Arc<FileData>> {
        let path = self.resolve_import_path(from, import_path)?;
        self.get(&path)
    }

    pub fn index_folder_limited(&self, folder: &Path, max_files: usize) -> usize {
        let paths = solidity_files_in(folder);
        if paths.len() > max_files {
            tracing::warn!("skipped {} ({} files)", folder.display(), paths.len());
            return 0;
        }
        self.index_paths(paths)
    }

    pub fn index_folder(&self, folder: &Path) -> usize {
        self.index_paths(solidity_files_in(folder))
    }

    fn index_paths(&self, paths: Vec<PathBuf>) -> usize {
        let loaded: Vec<(Arc<Path>, Arc<FileData>)> = paths
            .par_iter()
            .filter_map(|path| {
                let text = std::fs::read_to_string(path).ok()?;
                let key: Arc<Path> = Arc::from(path.as_path());
                Some((key.clone(), Arc::new(FileData::new(key, Arc::from(text)))))
            })
            .collect();
        let count = loaded.len();
        let mut files = self.files.write();
        for (key, data) in loaded {
            if !self.open_files.read().contains(&key) {
                files.insert(key, data);
            }
        }
        drop(files);
        self.bump();
        count
    }

    pub fn analysis(&self, path: &Path) -> Option<Arc<Analysis>> {
        let generation = self.generation();
        if let Some((stamp, analysis)) = self.analyses.lock().get(path) {
            if *stamp == generation {
                return Some(analysis.clone());
            }
        }
        let file = self.get(path)?;
        let analysis = Arc::new(crate::analyze::analyze_file(self, &file));
        self.analyses.lock().insert(file.path.clone(), (generation, analysis.clone()));
        Some(analysis)
    }
}

pub fn solidity_files_in(folder: &Path) -> Vec<PathBuf> {
    let walker = WalkBuilder::new(folder)
        .filter_entry(|entry| {
            let name = entry.file_name().to_str().unwrap_or("");
            if entry.depth() == 0 {
                return true;
            }
            !matches!(name, "node_modules" | "target" | "out" | "artifacts" | "cache" | ".git")
        })
        .build();
    walker
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|extension| extension == "sol"))
        .map(|entry| entry.path().to_path_buf())
        .collect()
}
