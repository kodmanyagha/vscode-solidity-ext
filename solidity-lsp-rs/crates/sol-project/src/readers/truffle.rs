use super::script_text::{read_compiler_settings, read_string, without_comments};
use crate::framework::Framework;
use crate::project::Project;
use std::path::Path;

pub fn read_truffle(project: &mut Project, config_path: &Path) {
    let root = project.root.clone();
    project.frameworks.push(Framework::Truffle);
    project.config_files.push(config_path.to_path_buf());
    let text = without_comments(&std::fs::read_to_string(config_path).unwrap_or_default());
    let folder = read_string(&text, "contracts_directory").unwrap_or_else(|| "contracts".to_string());
    project.add_source_folder(root.join(folder.trim_start_matches("./")));
    project.add_library_folder(root.join("node_modules"));
    project.settings = read_compiler_settings(&text);
}
