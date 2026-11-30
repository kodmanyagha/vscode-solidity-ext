use super::closure::Closure;
use sol_project::CompilerSettings;
use serde_json::{json, Value};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Diagnostics,
    Full,
}

pub fn build_input(closure: &Closure, settings: &CompilerSettings, mode: Mode, extra_remappings: &[String]) -> Value {
    let mut sources = serde_json::Map::new();
    for unit in &closure.sources {
        sources.insert(unit.key.clone(), json!({ "content": unit.text }));
    }
    let contract_outputs: Vec<&str> = match mode {
        Mode::Diagnostics => vec!["abi"],
        Mode::Full => vec![
            "abi",
            "evm.bytecode.object",
            "evm.bytecode.sourceMap",
            "evm.deployedBytecode.object",
            "evm.deployedBytecode.sourceMap",
            "evm.methodIdentifiers",
            "evm.gasEstimates",
            "storageLayout",
            "devdoc",
            "userdoc",
            "metadata",
        ],
    };
    let file_outputs: Vec<&str> = vec!["ast"];
    let mut remappings: Vec<String> = extra_remappings.to_vec();
    remappings.extend(closure.remappings.iter().cloned());
    let mut compiler_settings = json!({
        "remappings": remappings,
        "outputSelection": { "*": { "*": contract_outputs, "": file_outputs } },
    });
    if settings.optimizer_enabled.is_some() || settings.optimizer_runs.is_some() {
        compiler_settings["optimizer"] = json!({
            "enabled": settings.optimizer_enabled.unwrap_or(false),
            "runs": settings.optimizer_runs.unwrap_or(200),
        });
    }
    if let Some(evm_version) = &settings.evm_version {
        compiler_settings["evmVersion"] = json!(evm_version);
    }
    if settings.via_ir == Some(true) {
        compiler_settings["viaIR"] = json!(true);
    }
    json!({ "language": "Solidity", "sources": sources, "settings": compiler_settings })
}
