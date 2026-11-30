use super::path_tools::{relative_import, source_name};
use crate::project::Project;
use std::path::Path;

pub fn import_text_for(project: &Project, from_file: &Path, to_file: &Path) -> String {
    let text = to_file.to_string_lossy().replace('\\', "/");
    if let Some(index) = text.rfind("/node_modules/") {
        return text[index + "/node_modules/".len()..].to_string();
    }
    let relative = source_name(&project.root, to_file);
    let mut best: Option<(usize, String)> = None;
    for remapping in &project.remappings {
        if !remapping.context.is_empty() {
            continue;
        }
        let target = remapping.target.trim_start_matches("./");
        if target.is_empty() || !relative.starts_with(target) {
            continue;
        }
        let candidate = format!("{}{}", remapping.prefix, &relative[target.len()..]);
        if best.as_ref().is_none_or(|(length, _)| target.len() > *length) {
            best = Some((target.len(), candidate));
        }
    }
    if let Some((_, candidate)) = best {
        return candidate;
    }
    for library in &project.library_folders {
        if to_file.starts_with(library) {
            let inside = source_name(library, to_file);
            return inside;
        }
    }
    relative_import(from_file, to_file)
}
