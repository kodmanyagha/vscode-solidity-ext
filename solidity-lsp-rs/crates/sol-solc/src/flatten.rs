use rustc_hash::FxHashSet;
use sol_project::resolver::resolve_import;
use sol_project::Project;
use sol_syntax::ast::Item;
use std::path::{Path, PathBuf};

pub fn flatten(project: &Project, entry: &Path, read: &dyn Fn(&Path) -> Option<String>) -> Result<String, String> {
    let entry = std::fs::canonicalize(entry).map_err(|error| error.to_string())?;
    let mut visited: FxHashSet<PathBuf> = FxHashSet::default();
    let mut output = String::new();
    let mut first_license_written = false;
    visit(project, &entry, read, &mut visited, &mut output, &mut first_license_written)?;
    Ok(output)
}

fn visit(
    project: &Project,
    path: &Path,
    read: &dyn Fn(&Path) -> Option<String>,
    visited: &mut FxHashSet<PathBuf>,
    output: &mut String,
    license_written: &mut bool,
) -> Result<(), String> {
    if !visited.insert(path.to_path_buf()) {
        return Ok(());
    }
    let text = read(path)
        .or_else(|| std::fs::read_to_string(path).ok())
        .ok_or_else(|| format!("cannot read {}", path.display()))?;
    let parsed = sol_syntax::parse(&text);
    let mut cut_ranges: Vec<(usize, usize)> = Vec::new();
    for item in &parsed.items {
        if let Item::Import(import) = item {
            if let Some(found) = resolve_import(project, path, &import.path) {
                visit(project, &found, read, visited, output, license_written)?;
            }
            cut_ranges.push((import.span.start as usize, import.span.end as usize));
        }
    }
    let mut body = String::new();
    let mut cursor = 0;
    for (start, end) in cut_ranges {
        body.push_str(&text[cursor..start]);
        cursor = end;
    }
    body.push_str(&text[cursor..]);
    let mut cleaned = String::new();
    for line in body.lines() {
        if line.contains("SPDX-License-Identifier") {
            if *license_written {
                cleaned.push_str(&format!("// {}\n", line.trim_start_matches('/').trim().replace("SPDX-License-Identifier", "License")));
                continue;
            }
            *license_written = true;
        }
        cleaned.push_str(line);
        cleaned.push('\n');
    }
    output.push_str(&format!("// File: {}\n", path.display()));
    output.push_str(cleaned.trim_start_matches('\n'));
    output.push('\n');
    Ok(())
}
