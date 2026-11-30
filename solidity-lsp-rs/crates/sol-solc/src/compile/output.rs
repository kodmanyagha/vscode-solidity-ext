use super::closure::Closure;
use serde_json::Value;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticLevel {
    Error,
    Warning,
    Info,
}

#[derive(Debug, Clone)]
pub struct RelatedLocation {
    pub path: PathBuf,
    pub start: usize,
    pub end: usize,
    pub message: String,
}

#[derive(Debug, Clone)]
pub struct SolcDiagnostic {
    pub path: PathBuf,
    pub start: usize,
    pub end: usize,
    pub level: DiagnosticLevel,
    pub code: Option<String>,
    pub kind: String,
    pub message: String,
    pub related: Vec<RelatedLocation>,
}

#[derive(Debug, Clone, Default)]
pub struct CompiledContract {
    pub path: PathBuf,
    pub name: String,
    pub abi: Value,
    pub bytecode: String,
    pub deployed_bytecode: String,
    pub bytecode_source_map: String,
    pub deployed_source_map: String,
    pub method_identifiers: Value,
    pub gas_estimates: Value,
    pub storage_layout: Value,
    pub dev_doc: Value,
    pub user_doc: Value,
    pub metadata: String,
}

#[derive(Debug, Clone, Default)]
pub struct CompileResult {
    pub version: String,
    pub diagnostics: Vec<SolcDiagnostic>,
    pub contracts: Vec<CompiledContract>,
    pub source_paths: Vec<(String, PathBuf)>,
    pub source_ids: Vec<(u32, PathBuf)>,
}

impl CompileResult {
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(|item| item.level == DiagnosticLevel::Error)
    }
}

fn level_of(text: &str) -> DiagnosticLevel {
    match text {
        "error" => DiagnosticLevel::Error,
        "warning" => DiagnosticLevel::Warning,
        _ => DiagnosticLevel::Info,
    }
}

fn path_of(closure: &Closure, key: &str) -> Option<PathBuf> {
    closure.sources.iter().find(|unit| unit.key == key).map(|unit| unit.path.clone())
}

pub fn parse_output(output: &Value, closure: &Closure, entry: &std::path::Path, version: &str) -> CompileResult {
    let mut result = CompileResult { version: version.to_string(), ..CompileResult::default() };
    result.source_paths = closure.sources.iter().map(|unit| (unit.key.clone(), unit.path.clone())).collect();
    if let Some(sources) = output.get("sources").and_then(|item| item.as_object()) {
        for (key, data) in sources {
            if let (Some(id), Some(path)) = (data.get("id").and_then(|item| item.as_u64()), path_of(closure, key)) {
                result.source_ids.push((id as u32, path));
            }
        }
    }
    if let Some(errors) = output.get("errors").and_then(|item| item.as_array()) {
        for error in errors {
            result.diagnostics.push(parse_error(error, closure, entry));
        }
    }
    if let Some(contracts) = output.get("contracts").and_then(|item| item.as_object()) {
        for (file_key, inner) in contracts {
            let Some(path) = path_of(closure, file_key) else { continue };
            let Some(inner) = inner.as_object() else { continue };
            for (name, data) in inner {
                result.contracts.push(parse_contract(path.clone(), name, data));
            }
        }
    }
    result
}

fn parse_error(error: &Value, closure: &Closure, entry: &std::path::Path) -> SolcDiagnostic {
    let location = error.get("sourceLocation");
    let (path, start, end) = match location {
        Some(location) => {
            let key = location.get("file").and_then(|item| item.as_str()).unwrap_or("");
            let path = path_of(closure, key).unwrap_or_else(|| entry.to_path_buf());
            let start = location.get("start").and_then(|item| item.as_i64()).unwrap_or(0).max(0) as usize;
            let end = location.get("end").and_then(|item| item.as_i64()).unwrap_or(0).max(0) as usize;
            (path, start, end)
        }
        None => (entry.to_path_buf(), 0, 0),
    };
    let mut related = Vec::new();
    if let Some(items) = error.get("secondarySourceLocations").and_then(|item| item.as_array()) {
        for item in items {
            let key = item.get("file").and_then(|value| value.as_str()).unwrap_or("");
            let Some(path) = path_of(closure, key) else { continue };
            related.push(RelatedLocation {
                path,
                start: item.get("start").and_then(|value| value.as_i64()).unwrap_or(0).max(0) as usize,
                end: item.get("end").and_then(|value| value.as_i64()).unwrap_or(0).max(0) as usize,
                message: item.get("message").and_then(|value| value.as_str()).unwrap_or("").to_string(),
            });
        }
    }
    SolcDiagnostic {
        path,
        start,
        end,
        level: level_of(error.get("severity").and_then(|item| item.as_str()).unwrap_or("error")),
        code: error.get("errorCode").and_then(|item| item.as_str()).map(str::to_string),
        kind: error.get("type").and_then(|item| item.as_str()).unwrap_or("").to_string(),
        message: error.get("message").and_then(|item| item.as_str()).unwrap_or("").to_string(),
        related,
    }
}

fn text_at(value: &Value, path: &[&str]) -> String {
    let mut current = value;
    for key in path {
        match current.get(*key) {
            Some(next) => current = next,
            None => return String::new(),
        }
    }
    current.as_str().unwrap_or("").to_string()
}

fn value_at(value: &Value, path: &[&str]) -> Value {
    let mut current = value;
    for key in path {
        match current.get(*key) {
            Some(next) => current = next,
            None => return Value::Null,
        }
    }
    current.clone()
}

fn parse_contract(path: PathBuf, name: &str, data: &Value) -> CompiledContract {
    CompiledContract {
        path,
        name: name.to_string(),
        abi: value_at(data, &["abi"]),
        bytecode: text_at(data, &["evm", "bytecode", "object"]),
        deployed_bytecode: text_at(data, &["evm", "deployedBytecode", "object"]),
        bytecode_source_map: text_at(data, &["evm", "bytecode", "sourceMap"]),
        deployed_source_map: text_at(data, &["evm", "deployedBytecode", "sourceMap"]),
        method_identifiers: value_at(data, &["evm", "methodIdentifiers"]),
        gas_estimates: value_at(data, &["evm", "gasEstimates"]),
        storage_layout: value_at(data, &["storageLayout"]),
        dev_doc: value_at(data, &["devdoc"]),
        user_doc: value_at(data, &["userdoc"]),
        metadata: text_at(data, &["metadata"]),
    }
}
