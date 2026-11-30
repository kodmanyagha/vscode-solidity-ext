use crate::diagnostics::publish_file;
use crate::state::State;
use std::path::PathBuf;

const MAX_DEPENDENCY_FILES: usize = 30_000;

pub fn index_workspace(state: &State) {
    state.status("indexing", "Indexing Solidity files");
    let folders: Vec<PathBuf> = state.projects.workspace_folders();
    let mut total = 0;
    for folder in &folders {
        total += state.index.index_folder(folder);
    }
    tracing::info!("indexed {} workspace files", total);
    if state.settings.read().index_dependencies {
        let mut dependency_total = 0;
        for root in state.projects.all_roots() {
            let project = state.projects.project_at(&root);
            let mut libraries = project.library_folders.clone();
            libraries.extend(project.package_stores.iter().cloned());
            for library in libraries {
                if library.is_dir() {
                    dependency_total += state.index.index_folder_limited(&library, MAX_DEPENDENCY_FILES);
                }
            }
        }
        tracing::info!("indexed {} dependency files", dependency_total);
    }
    state.status("ready", "Solidity ready");
    let open: Vec<PathBuf> = state.index.loaded_files().into_iter().filter(|file| state.index.is_open(&file.path)).map(|file| file.path.to_path_buf()).collect();
    for path in open {
        publish_file(state, &path);
    }
}
