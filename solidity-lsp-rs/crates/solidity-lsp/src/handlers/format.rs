use crate::convert::uri_to_path;
use crate::state::State;
use lsp_types::{DocumentFormattingParams, DocumentRangeFormattingParams, FormattingOptions, Position, Range, TextEdit};
use sol_format::{format_lines, format_text, Options};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

fn builtin_options(options: &FormattingOptions) -> Options {
    if options.insert_spaces {
        Options::spaces(options.tab_size as usize)
    } else {
        Options::tab()
    }
}

const FORGE_TIMEOUT: Duration = Duration::from_secs(5);

fn run_filter(mut command: Command, text: &str) -> Option<String> {
    let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut stdin = child.stdin.take()?;
    let mut stdout = child.stdout.take()?;
    let input = text.to_string();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(input.as_bytes());
    });
    let reader = std::thread::spawn(move || {
        let mut output = Vec::new();
        let _ = stdout.read_to_end(&mut output);
        output
    });
    let started = Instant::now();
    let status = loop {
        if let Some(status) = child.try_wait().ok()? {
            break status;
        }
        if started.elapsed() > FORGE_TIMEOUT {
            let _ = child.kill();
            let _ = child.wait();
            tracing::warn!("formatter timed out after {:?}", FORGE_TIMEOUT);
            return None;
        }
        std::thread::sleep(Duration::from_millis(5));
    };
    let _ = writer.join();
    let output = reader.join().ok()?;
    if !status.success() {
        return None;
    }
    String::from_utf8(output).ok().filter(|result| !result.trim().is_empty())
}

fn forge_name() -> &'static str {
    if cfg!(windows) {
        "forge.exe"
    } else {
        "forge"
    }
}

fn find_forge() -> Option<PathBuf> {
    let name = forge_name();
    if let Some(paths) = std::env::var_os("PATH") {
        for folder in std::env::split_paths(&paths) {
            let candidate = folder.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"))?;
    let candidate = PathBuf::from(home).join(".foundry").join("bin").join(name);
    candidate.is_file().then_some(candidate)
}

fn forge_format(root: &Path, text: &str) -> Option<String> {
    let forge = find_forge()?;
    let mut command = Command::new(forge);
    command.args(["fmt", "--raw", "-"]).current_dir(root);
    run_filter(command, text)
}

fn external_format(state: &State, path: &Path, text: &str) -> Option<String> {
    let preference = state.settings.read().formatter.clone();
    if preference == "builtin" || preference == "none" {
        return None;
    }
    let project = state.projects.project_for_file(path);
    let result = forge_format(&project.root, text);
    if result.is_none() {
        tracing::debug!("forge fmt unavailable or failed for {}, using the built-in formatter", path.display());
    }
    result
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
