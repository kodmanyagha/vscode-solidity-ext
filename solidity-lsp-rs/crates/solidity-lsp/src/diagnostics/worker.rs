use super::publish::publish_file;
use crate::state::State;
use crossbeam_channel::{Receiver, RecvTimeoutError};
use rustc_hash::FxHashMap;
use sol_solc::{Mode, Request};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone)]
pub struct CompileJob {
    pub entry: PathBuf,
    pub full: bool,
    pub immediate: bool,
}

pub fn start_worker(state: Arc<State>, jobs: Receiver<CompileJob>) {
    let started = std::thread::Builder::new()
        .name("solidity-lsp-compile".into())
        .spawn(move || loop {
            let Ok(first) = jobs.recv() else { return };
            let mut pending: FxHashMap<PathBuf, CompileJob> = FxHashMap::default();
            let mut immediate = first.immediate;
            merge(&mut pending, first);
            while !immediate {
                let delay = state.settings.read().compile_delay_ms;
                match jobs.recv_timeout(Duration::from_millis(delay)) {
                    Ok(job) => {
                        immediate = job.immediate;
                        merge(&mut pending, job);
                    }
                    Err(RecvTimeoutError::Timeout) => break,
                    Err(RecvTimeoutError::Disconnected) => return,
                }
            }
            while let Ok(job) = jobs.try_recv() {
                merge(&mut pending, job);
            }
            for job in pending.into_values() {
                run_job(&state, &job);
            }
        });
    if let Err(error) = started {
        tracing::error!("cannot start compile worker: {}", error);
    }
}

fn merge(pending: &mut FxHashMap<PathBuf, CompileJob>, job: CompileJob) {
    match pending.get_mut(&job.entry) {
        Some(existing) => {
            existing.full |= job.full;
            existing.immediate |= job.immediate;
        }
        None => {
            pending.insert(job.entry.clone(), job);
        }
    }
}

fn run_job(state: &State, job: &CompileJob) {
    let project = state.projects.project_for_file(&job.entry);
    let settings = state.settings.read().clone();
    let mode = if job.full { Mode::Full } else { Mode::Diagnostics };
    let request = Request {
        project: &project,
        entry: &job.entry,
        mode,
        solc_path: settings.solc_path.clone(),
        version: settings.solc_version.clone(),
    };
    let read = |path: &Path| {
        if state.index.is_open(path) {
            return state.index.get(path).map(|file| file.text.to_string());
        }
        None
    };
    state.status("compiling", "Compiling");
    let progress = |text: &str| state.status("progress", text);
    match state.compiler.compile(&request, &read, &progress) {
        Ok(result) => {
            let old_paths = affected_paths(state, &job.entry);
            let errors = result.diagnostics.iter().filter(|item| item.level == sol_solc::DiagnosticLevel::Error).count();
            let warnings = result.diagnostics.len() - errors;
            state.solc_by_entry.lock().insert(job.entry.clone(), result.diagnostics.clone());
            if job.full {
                state.artifacts.lock().insert(job.entry.clone(), result.contracts.clone());
            }
            let mut paths = affected_paths(state, &job.entry);
            paths.extend(old_paths);
            paths.sort();
            paths.dedup();
            for path in paths {
                publish_file(state, &path);
            }
            let text = format!("solc {} · {} errors, {} warnings", result.version, errors, warnings);
            state.status(if errors > 0 { "error" } else { "ok" }, &text);
        }
        Err(error) => {
            tracing::warn!("compile failed: {}", error);
            state.status("failed", &error);
        }
    }
}

pub fn affected_paths(state: &State, entry: &Path) -> Vec<PathBuf> {
    let mut paths = vec![entry.to_path_buf()];
    if let Some(items) = state.solc_by_entry.lock().get(entry) {
        for item in items {
            paths.push(item.path.clone());
        }
    }
    paths
}
