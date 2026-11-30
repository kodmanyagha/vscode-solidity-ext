use crate::convert::{path_to_uri, uri_to_path};
use crate::diagnostics::{publish_file, CompileJob};
use crate::settings::Settings;
use crate::state::State;
use lsp_types::*;
use serde_json::Value;
use sol_syntax::{LineIndex, Position as SyntaxPosition};
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn parse<P: serde::de::DeserializeOwned>(params: Value) -> Option<P> {
    serde_json::from_value(params).ok()
}

pub fn apply_changes(text: &str, changes: Vec<TextDocumentContentChangeEvent>) -> String {
    let mut current = text.to_string();
    for change in changes {
        match change.range {
            None => current = change.text,
            Some(range) => {
                let index = LineIndex::new(&current);
                let start = index.offset(&current, SyntaxPosition { line: range.start.line, column: range.start.character });
                let end = index.offset(&current, SyntaxPosition { line: range.end.line, column: range.end.character });
                let (start, end) = (start.min(current.len()), end.min(current.len()).max(start.min(current.len())));
                current.replace_range(start..end, &change.text);
            }
        }
    }
    current
}

fn queue_compile(state: &State, path: &Path, immediate: bool, full: bool) {
    let _ = state.compile_queue.send(CompileJob { entry: path.to_path_buf(), full, immediate });
}

pub fn handle_notification(state: &Arc<State>, method: &str, params: Value) {
    match method {
        "textDocument/didOpen" => {
            let Some(params) = parse::<DidOpenTextDocumentParams>(params) else { return };
            let Some(path) = uri_to_path(&params.text_document.uri) else { return };
            state.index.set_text(&path, &params.text_document.text);
            publish_file(state, &path);
            queue_compile(state, &path, true, false);
        }
        "textDocument/didChange" => {
            let Some(params) = parse::<DidChangeTextDocumentParams>(params) else { return };
            let Some(path) = uri_to_path(&params.text_document.uri) else { return };
            let old = state.index.get(&path).map(|file| file.text.to_string()).unwrap_or_default();
            let new_text = apply_changes(&old, params.content_changes);
            state.index.set_text(&path, &new_text);
            publish_file(state, &path);
            if state.settings.read().compile_on_type {
                queue_compile(state, &path, false, false);
            }
        }
        "textDocument/didSave" => {
            let Some(params) = parse::<DidSaveTextDocumentParams>(params) else { return };
            let Some(path) = uri_to_path(&params.text_document.uri) else { return };
            let full = state.settings.read().full_compile_on_save;
            queue_compile(state, &path, true, full);
        }
        "textDocument/didClose" => {
            let Some(params) = parse::<DidCloseTextDocumentParams>(params) else { return };
            let Some(path) = uri_to_path(&params.text_document.uri) else { return };
            state.index.close(&path);
            let affected = crate::diagnostics::affected_paths(state, &path);
            state.solc_by_entry.lock().remove(&path);
            for item in affected {
                publish_file(state, &item);
            }
        }
        "workspace/didChangeConfiguration" => {
            let Some(params) = parse::<DidChangeConfigurationParams>(params) else { return };
            apply_settings(state, &params.settings);
        }
        "workspace/didChangeWatchedFiles" => {
            let Some(params) = parse::<DidChangeWatchedFilesParams>(params) else { return };
            handle_watched_files(state, params);
        }
        "workspace/didChangeWorkspaceFolders" => {
            let Some(params) = parse::<DidChangeWorkspaceFoldersParams>(params) else { return };
            let mut folders = state.projects.workspace_folders();
            for removed in params.event.removed {
                if let Some(path) = uri_to_path(&removed.uri) {
                    folders.retain(|item| item != &path);
                }
            }
            for added in params.event.added {
                if let Some(path) = uri_to_path(&added.uri) {
                    folders.push(path);
                }
            }
            state.projects.set_workspace_folders(folders);
            let worker_state = state.clone();
            rayon::spawn(move || crate::workspace::index_workspace(&worker_state));
        }
        _ => {}
    }
}

pub fn apply_settings(state: &State, value: &Value) {
    let section = value.get("solidity").unwrap_or(value);
    let settings = Settings::from_value(section);
    let remappings: Vec<sol_project::Remapping> =
        settings.remappings.iter().filter_map(|line| sol_project::Remapping::parse(line)).collect();
    state.projects.set_manual_roots(settings.roots.clone());
    state.projects.set_extra_remappings(remappings);
    state.index.clear_import_cache();
    *state.settings.write() = settings;
}

fn is_config_file(path: &Path) -> bool {
    let name = path.file_name().and_then(|item| item.to_str()).unwrap_or("");
    name == "foundry.toml"
        || name == "remappings.txt"
        || name == "package.json"
        || name.starts_with("hardhat.config.")
        || name.starts_with("ape-config.")
        || name.starts_with("brownie-config.")
        || name == "truffle-config.js"
        || name == "truffle.js"
}

fn handle_watched_files(state: &Arc<State>, params: DidChangeWatchedFilesParams) {
    let mut config_changed = false;
    let mut changed_sources: Vec<PathBuf> = Vec::new();
    for event in params.changes {
        let Some(path) = uri_to_path(&event.uri) else { continue };
        if is_config_file(&path) {
            config_changed = true;
        } else if path.extension().is_some_and(|extension| extension == "sol") {
            changed_sources.push(path);
        }
    }
    for path in &changed_sources {
        state.index.reload_from_disk(path);
    }
    if config_changed {
        state.projects.forget_all();
        state.index.clear_import_cache();
    }
    if config_changed || !changed_sources.is_empty() {
        let open: Vec<PathBuf> = state
            .index
            .loaded_files()
            .into_iter()
            .filter(|file| state.index.is_open(&file.path))
            .map(|file| file.path.to_path_buf())
            .collect();
        for path in open {
            publish_file(state, &path);
            queue_compile(state, &path, false, false);
        }
    }
    let _ = path_to_uri;
}
