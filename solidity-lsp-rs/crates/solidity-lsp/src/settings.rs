use serde_json::Value;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Settings {
    pub solc_path: Option<PathBuf>,
    pub solc_version: Option<String>,
    pub compile_on_type: bool,
    pub compile_delay_ms: u64,
    pub full_compile_on_save: bool,
    pub roots: Vec<PathBuf>,
    pub remappings: Vec<String>,
    pub formatter: String,
    pub inlay_hints: bool,
    pub code_lens: bool,
    pub unused_hints: bool,
    pub index_dependencies: bool,
    pub default_license: String,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            solc_path: None,
            solc_version: None,
            compile_on_type: true,
            compile_delay_ms: 600,
            full_compile_on_save: false,
            roots: Vec::new(),
            remappings: Vec::new(),
            formatter: "auto".to_string(),
            inlay_hints: true,
            code_lens: true,
            unused_hints: true,
            index_dependencies: true,
            default_license: "MIT".to_string(),
        }
    }
}

fn text(value: &Value, path: &[&str]) -> Option<String> {
    let mut current = value;
    for key in path {
        current = current.get(*key)?;
    }
    current.as_str().filter(|item| !item.trim().is_empty()).map(str::to_string)
}

fn flag(value: &Value, path: &[&str]) -> Option<bool> {
    let mut current = value;
    for key in path {
        current = current.get(*key)?;
    }
    current.as_bool()
}

fn list(value: &Value, key: &str) -> Vec<String> {
    value
        .get(key)
        .and_then(|item| item.as_array())
        .map(|items| items.iter().filter_map(|item| item.as_str().map(str::to_string)).collect())
        .unwrap_or_default()
}

impl Settings {
    pub fn from_value(value: &Value) -> Settings {
        let defaults = Settings::default();
        Settings {
            solc_path: text(value, &["solc", "path"]).map(PathBuf::from),
            solc_version: text(value, &["solc", "version"]).filter(|item| item != "auto"),
            compile_on_type: flag(value, &["compile", "onType"]).unwrap_or(defaults.compile_on_type),
            compile_delay_ms: value
                .get("compile")
                .and_then(|item| item.get("delayMs"))
                .and_then(|item| item.as_u64())
                .unwrap_or(defaults.compile_delay_ms),
            full_compile_on_save: flag(value, &["compile", "fullOnSave"]).unwrap_or(defaults.full_compile_on_save),
            roots: list(value, "roots").into_iter().map(PathBuf::from).collect(),
            remappings: list(value, "remappings"),
            formatter: text(value, &["formatter"]).unwrap_or(defaults.formatter),
            inlay_hints: flag(value, &["inlayHints", "enabled"]).unwrap_or(defaults.inlay_hints),
            code_lens: flag(value, &["codeLens", "enabled"]).unwrap_or(defaults.code_lens),
            unused_hints: flag(value, &["diagnostics", "unused"]).unwrap_or(defaults.unused_hints),
            index_dependencies: flag(value, &["index", "dependencies"]).unwrap_or(defaults.index_dependencies),
            default_license: text(value, &["defaultLicense"]).unwrap_or(defaults.default_license),
        }
    }
}
