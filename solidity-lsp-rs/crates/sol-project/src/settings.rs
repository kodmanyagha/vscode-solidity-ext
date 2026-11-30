#[derive(Debug, Clone, Default, PartialEq)]
pub struct CompilerSettings {
    pub versions: Vec<String>,
    pub optimizer_enabled: Option<bool>,
    pub optimizer_runs: Option<u32>,
    pub evm_version: Option<String>,
    pub via_ir: Option<bool>,
}
