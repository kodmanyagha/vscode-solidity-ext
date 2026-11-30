use crate::convert::{path_to_uri, uri_to_path};
use crate::diagnostics::CompileJob;
use crate::state::State;
use lsp_types::ExecuteCommandParams;
use serde_json::{json, Value};
use sol_solc::{CompiledContract, DiagnosticLevel, Mode, Request};
use std::path::{Path, PathBuf};

fn path_argument(params: &ExecuteCommandParams, position: usize) -> Option<PathBuf> {
    let text = params.arguments.get(position)?.as_str()?;
    let uri: lsp_types::Uri = text.parse().ok()?;
    uri_to_path(&uri)
}

fn contract_json(contract: &CompiledContract) -> Value {
    json!({
        "name": contract.name,
        "path": contract.path,
        "uri": path_to_uri(&contract.path).map(|uri| uri.as_str().to_string()),
        "abi": contract.abi,
        "bytecode": contract.bytecode,
        "deployedBytecode": contract.deployed_bytecode,
        "methodIdentifiers": contract.method_identifiers,
        "gasEstimates": contract.gas_estimates,
        "storageLayout": contract.storage_layout,
        "devdoc": contract.dev_doc,
        "userdoc": contract.user_doc,
        "metadata": contract.metadata,
        "sourceMap": contract.deployed_source_map,
        "bytecodeSourceMap": contract.bytecode_source_map,
    })
}

fn compile_now(state: &State, entries: &[PathBuf], mode: Mode) -> Result<Value, String> {
    let Some(first) = entries.first() else { return Err("nothing to compile".to_string()) };
    let project = state.projects.project_for_file(first);
    let settings = state.settings.read().clone();
    let request = Request {
        project: &project,
        entry: first,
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
    let progress = |text: &str| state.status("progress", text);
    let result = state.compiler.compile_many(&request, entries, &read, &progress)?;
    let diagnostics: Vec<Value> = result
        .diagnostics
        .iter()
        .map(|item| {
            let level = match item.level {
                DiagnosticLevel::Error => "error",
                DiagnosticLevel::Warning => "warning",
                DiagnosticLevel::Info => "info",
            };
            json!({ "path": item.path, "level": level, "message": item.message, "code": item.code })
        })
        .collect();
    let contracts: Vec<Value> = result.contracts.iter().map(contract_json).collect();
    for entry in entries {
        state.solc_by_entry.lock().insert(entry.clone(), result.diagnostics.clone());
        crate::diagnostics::publish_file(state, entry);
    }
    state.artifacts.lock().insert(first.clone(), result.contracts.clone());
    let sources: Vec<Value> = result.source_ids.iter().map(|(id, path)| json!({ "id": id, "path": path })).collect();
    let source_keys: serde_json::Map<String, Value> =
        result.source_paths.iter().map(|(key, path)| (key.clone(), json!(path))).collect();
    Ok(json!({
        "version": result.version,
        "hasErrors": result.has_errors(),
        "diagnostics": diagnostics,
        "contracts": contracts,
        "sources": sources,
        "sourceKeys": source_keys,
    }))
}

pub fn project_entries(state: &State, any_file: &Path) -> Vec<PathBuf> {
    let project = state.projects.project_for_file(any_file);
    let mut entries = Vec::new();
    for folder in &project.source_folders {
        let in_tests = folder.ends_with("test") || folder.ends_with("script");
        if in_tests {
            continue;
        }
        entries.extend(sol_index::solidity_files_in(folder));
    }
    entries.sort();
    entries.dedup();
    entries
}

pub fn execute_command(state: &State, params: ExecuteCommandParams) -> Result<Value, String> {
    match params.command.as_str() {
        "solidity-lsp.projectInfo" => {
            let path = path_argument(&params, 0).ok_or("a file is needed")?;
            Ok(json!(state.projects.project_for_file(&path).describe()))
        }
        "solidity-lsp.compileFile" => {
            let path = path_argument(&params, 0).ok_or("a file is needed")?;
            compile_now(state, &[path], Mode::Full)
        }
        "solidity-lsp.compileProject" => {
            let path = path_argument(&params, 0).ok_or("a file is needed")?;
            let entries = project_entries(state, &path);
            compile_now(state, &entries, Mode::Full)
        }
        "solidity-lsp.analyze" => {
            let path = path_argument(&params, 0).ok_or("a file is needed")?;
            let file = state.index.get(&path).ok_or("file is not known")?;
            let findings: Vec<Value> = state
                .index
                .audit(&path)
                .into_iter()
                .map(|item| {
                    let range = crate::convert::to_range(&file, item.span);
                    json!({
                        "range": range,
                        "level": item.level.name(),
                        "id": item.id,
                        "title": item.title,
                        "advice": item.advice,
                    })
                })
                .collect();
            Ok(json!(findings))
        }
        "solidity-lsp.flatten" => {
            let path = path_argument(&params, 0).ok_or("a file is needed")?;
            let project = state.projects.project_for_file(&path);
            let read = |item: &Path| {
                if state.index.is_open(item) {
                    return state.index.get(item).map(|file| file.text.to_string());
                }
                None
            };
            let text = sol_solc::flatten::flatten(&project, &path, &read)?;
            Ok(json!(text))
        }
        "solidity-lsp.inheritance" => {
            let path = path_argument(&params, 0).ok_or("a file is needed")?;
            Ok(inheritance_graph(state, &path))
        }
        "solidity-lsp.rescan" => {
            state.projects.forget_all();
            state.index.clear_import_cache();
            crate::workspace::index_workspace(state);
            Ok(Value::Null)
        }
        "solidity-lsp.recompileOpenFile" => {
            let path = path_argument(&params, 0).ok_or("a file is needed")?;
            let _ = state.compile_queue.send(CompileJob { entry: path, full: false, immediate: true });
            Ok(Value::Null)
        }
        "solidity-lsp.listProjects" => {
            let roots: Vec<Value> = state
                .projects
                .all_roots()
                .into_iter()
                .map(|root| {
                    let project = state.projects.project_at(&root);
                    json!({ "root": root, "frameworks": project.framework_title() })
                })
                .collect();
            Ok(json!(roots))
        }
        other => Err(format!("unknown command {}", other)),
    }
}

fn inheritance_graph(state: &State, path: &Path) -> Value {
    let Some(file) = state.index.get(path) else { return json!({ "nodes": [], "edges": [] }) };
    let mut nodes: Vec<Value> = Vec::new();
    let mut edges: Vec<Value> = Vec::new();
    let mut seen = rustc_hash::FxHashSet::default();
    let mut queue: Vec<sol_index::model::Target> = file.contract_indexes().into_iter().map(|index| file.target_of(index)).collect();
    while let Some(target) = queue.pop() {
        if !seen.insert(target.clone()) {
            continue;
        }
        let Some((owner, index)) = state.index.file_and_symbol(&target) else { continue };
        let symbol = &owner.symbols[index];
        let kind = crate::handlers::kind_name(symbol.kind);
        nodes.push(json!({ "id": format!("{}:{}", target.file.display(), target.name_start), "name": symbol.name, "kind": kind, "abstract": symbol.is_abstract }));
        for base in state.index.direct_bases(&target) {
            edges.push(json!({
                "from": format!("{}:{}", target.file.display(), target.name_start),
                "to": format!("{}:{}", base.file.display(), base.name_start),
            }));
            queue.push(base);
        }
    }
    json!({ "nodes": nodes, "edges": edges })
}
