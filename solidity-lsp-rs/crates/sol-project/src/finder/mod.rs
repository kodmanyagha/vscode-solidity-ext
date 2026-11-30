mod scan;
mod walk_up;

pub use scan::scan_roots;

use crate::project::Project;
use crate::readers::load_project;
use crate::remapping::Remapping;
use parking_lot::{Mutex, RwLock};
use rustc_hash::FxHashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;
use walk_up::{marker_root_above, plain_root_above};

struct CachedProject {
    project: Arc<Project>,
    stamps: Vec<(PathBuf, Option<SystemTime>)>,
}

fn stamp_of(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).and_then(|data| data.modified()).ok()
}

fn stamps_for(project: &Project) -> Vec<(PathBuf, Option<SystemTime>)> {
    let mut files = project.config_files.clone();
    files.push(project.root.join("remappings.txt"));
    files.push(project.root.join("package.json"));
    files
        .into_iter()
        .map(|file| {
            let stamp = stamp_of(&file);
            (file, stamp)
        })
        .collect()
}

#[derive(Default)]
pub struct ProjectSet {
    workspace_folders: RwLock<Vec<PathBuf>>,
    manual_roots: RwLock<Vec<PathBuf>>,
    extra_remappings: RwLock<Vec<Remapping>>,
    cache: Mutex<FxHashMap<PathBuf, CachedProject>>,
}

impl ProjectSet {
    pub fn new() -> ProjectSet {
        ProjectSet::default()
    }

    pub fn set_workspace_folders(&self, folders: Vec<PathBuf>) {
        *self.workspace_folders.write() = folders;
        self.cache.lock().clear();
    }

    pub fn workspace_folders(&self) -> Vec<PathBuf> {
        self.workspace_folders.read().clone()
    }

    pub fn set_manual_roots(&self, roots: Vec<PathBuf>) {
        *self.manual_roots.write() = roots;
        self.cache.lock().clear();
    }

    pub fn set_extra_remappings(&self, remappings: Vec<Remapping>) {
        *self.extra_remappings.write() = remappings;
        self.cache.lock().clear();
    }

    pub fn forget_all(&self) {
        self.cache.lock().clear();
    }

    pub fn root_for_file(&self, file: &Path) -> PathBuf {
        let manual = self.manual_roots.read();
        let best_manual = manual
            .iter()
            .filter(|root| file.starts_with(root))
            .max_by_key(|root| root.components().count());
        if let Some(root) = best_manual {
            return root.clone();
        }
        let workspace = self.workspace_for(file);
        if let Some(root) = marker_root_above(file, workspace.as_deref()) {
            return root;
        }
        plain_root_above(file, workspace.as_deref())
    }

    fn workspace_for(&self, file: &Path) -> Option<PathBuf> {
        self.workspace_folders
            .read()
            .iter()
            .filter(|folder| file.starts_with(folder))
            .max_by_key(|folder| folder.components().count())
            .cloned()
    }

    pub fn project_for_file(&self, file: &Path) -> Arc<Project> {
        let root = self.root_for_file(file);
        self.project_at(&root)
    }

    pub fn project_at(&self, root: &Path) -> Arc<Project> {
        let mut cache = self.cache.lock();
        if let Some(cached) = cache.get(root) {
            let fresh = cached.stamps.iter().all(|(path, stamp)| stamp_of(path) == *stamp);
            if fresh {
                return cached.project.clone();
            }
        }
        let mut project = load_project(root);
        for remapping in self.extra_remappings.read().iter() {
            project.add_remapping(remapping.clone());
        }
        let stamps = stamps_for(&project);
        let project = Arc::new(project);
        cache.insert(root.to_path_buf(), CachedProject { project: project.clone(), stamps });
        project
    }

    pub fn all_roots(&self) -> Vec<PathBuf> {
        let mut roots: Vec<PathBuf> = self.manual_roots.read().clone();
        for workspace in self.workspace_folders.read().iter() {
            for root in scan_roots(workspace) {
                if !roots.contains(&root) {
                    roots.push(root);
                }
            }
        }
        roots
    }
}
