use crate::Index;
use std::path::Path;

pub struct InlayHint {
    pub offset: usize,
    pub label: String,
}

impl Index {
    pub fn inlay_hints(&self, path: &Path, start: usize, end: usize) -> Vec<InlayHint> {
        let Some(analysis) = self.analysis(path) else { return Vec::new() };
        let Some(file) = self.get(path) else { return Vec::new() };
        let mut hints = Vec::new();
        for call in &analysis.calls {
            let Some((target_file, index)) = self.file_and_symbol(&call.target) else { continue };
            let parameters = &target_file.symbols[index].parameters;
            for (position, argument) in call.arguments.iter().enumerate() {
                let Some(parameter) = parameters.get(position) else { break };
                let Some(name) = &parameter.name else { continue };
                let start_offset = argument.start as usize;
                if start_offset < start || start_offset > end || argument.text(&file.text) == name {
                    continue;
                }
                hints.push(InlayHint { offset: start_offset, label: format!("{}:", name) });
            }
        }
        hints
    }
}
