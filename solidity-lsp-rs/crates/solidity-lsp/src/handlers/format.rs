use crate::convert::uri_to_path;
use crate::state::State;
use lsp_types::{DocumentFormattingParams, DocumentRangeFormattingParams, FormattingOptions, Position, Range, TextEdit};
use sol_format::{format_lines, format_text, Options};
use sol_project::Framework;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

fn builtin_options(options: &FormattingOptions) -> Options {
    if options.insert_spaces {
        Options::spaces(options.tab_size as usize)
    } else {
        Options::tab()
    }
}

fn run_filter(mut command: Command, text: &str) -> Option<String> {
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut stdin = child.stdin.take()?;
    let input = text.to_string();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
    });
    let output = child.wait_with_output().ok()?;
    let _ = writer.join();
    if !output.status.success() {
        return None;
    }
    String::from_utf8(output.stdout).ok().filter(|result| !result.trim().is_empty())
}

fn forge_format(root: &Path, text: &str) -> Option<String> {
    let mut command = Command::new("forge");
    command.args(["fmt", "--raw", "-"]).current_dir(root);
    run_filter(command, text)
}

fn prettier_format(root: &Path, file: &Path, text: &str) -> Option<String> {
    let mut folder = Some(root);
    while let Some(current) = folder {
        let binary = current.join("node_modules").join(".bin").join("prettier");
        let plugin = current.join("node_modules").join("prettier-plugin-solidity");
        if binary.is_file() && plugin.is_dir() {
            let mut command = Command::new(binary);
            command.arg("--stdin-filepath").arg(file).arg("--plugin").arg(plugin).current_dir(current);
            return run_filter(command, text);
        }
        folder = current.parent();
    }
    None
}

fn external_format(state: &State, path: &Path, text: &str) -> Option<String> {
    let preference = state.settings.read().formatter.clone();
    if preference == "builtin" || preference == "none" {
        return None;
    }
    let project = state.projects.project_for_file(path);
    let uses_foundry = project.has(Framework::Foundry);
    let uses_node = project.has(Framework::HardhatTwo) || project.has(Framework::HardhatThree) || project.has(Framework::Truffle);
    let try_forge = preference == "forge" || (preference == "auto" && uses_foundry);
    let try_prettier = preference == "prettier" || (preference == "auto" && uses_node);
    if try_forge {
        if let Some(result) = forge_format(&project.root, text) {
            return Some(result);
        }
    }
    if try_prettier {
        if let Some(result) = prettier_format(&project.root, path, text) {
            return Some(result);
        }
    }
    None
}

fn whole_document_edit(old: &str, new: String) -> Vec<TextEdit> {
    if old == new {
        return Vec::new();
    }
    let old_lines: Vec<&str> = old.split('\n').collect();
    let new_lines: Vec<&str> = new.split('\n').collect();
    let mut start = 0;
    while start < old_lines.len() && start < new_lines.len() && old_lines[start] == new_lines[start] {
        start += 1;
    }
    let mut old_end = old_lines.len();
    let mut new_end = new_lines.len();
    while old_end > start && new_end > start && old_lines[old_end - 1] == new_lines[new_end - 1] {
        old_end -= 1;
        new_end -= 1;
    }
    let replacement = new_lines[start..new_end].join("\n");
    let (range, text) = if old_end == old_lines.len() {
        let last_len = old_lines.last().map(|line| line.encode_utf16().count()).unwrap_or(0) as u32;
        let from = Position { line: start as u32, character: 0 };
        let to = Position { line: (old_lines.len() - 1) as u32, character: last_len };
        (Range { start: from, end: to }, replacement)
    } else {
        let from = Position { line: start as u32, character: 0 };
        let to = Position { line: old_end as u32, character: 0 };
        (Range { start: from, end: to }, format!("{}\n", replacement))
    };
    vec![TextEdit { range, new_text: text }]
}

pub fn format_document(state: &State, params: DocumentFormattingParams) -> Option<Vec<TextEdit>> {
    let path = uri_to_path(&params.text_document.uri)?;
    let file = state.index.get(&path)?;
    let formatted = match external_format(state, &path, &file.text) {
        Some(result) => result,
        None => {
            if state.settings.read().formatter == "none" {
                return None;
            }
            format_text(&file.text, &builtin_options(&params.options))
        }
    };
    Some(whole_document_edit(&file.text, formatted))
}

pub fn format_range(state: &State, params: DocumentRangeFormattingParams) -> Option<Vec<TextEdit>> {
    let path = uri_to_path(&params.text_document.uri)?;
    let file = state.index.get(&path)?;
    let mut options = builtin_options(&params.options);
    options.collapse_blank_lines = false;
    let lines = format_lines(&file.text, &options);
    let old_lines: Vec<&str> = file.text.lines().collect();
    if lines.len() != old_lines.len() {
        return None;
    }
    let mut edits = Vec::new();
    for line in params.range.start.line..=params.range.end.line.min(old_lines.len().saturating_sub(1) as u32) {
        let old = old_lines[line as usize];
        let new = &lines[line as usize];
        if old != new {
            let end = old.encode_utf16().count() as u32;
            edits.push(TextEdit {
                range: Range { start: Position { line, character: 0 }, end: Position { line, character: end } },
                new_text: new.clone(),
            });
        }
    }
    Some(edits)
}
