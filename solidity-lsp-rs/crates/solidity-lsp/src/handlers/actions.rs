use crate::convert::{path_to_uri, to_offset, to_range, uri_to_path};
use crate::state::State;
use lsp_types::{
    CodeAction, CodeActionKind, CodeActionOrCommand, CodeActionParams, Diagnostic, NumberOrString, TextEdit, Uri,
    WorkspaceEdit,
};
use sol_index::file_data::FileData;
use sol_index::model::SymbolKind;
use sol_index::queries::import_insert_offset;
use sol_syntax::Span;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

fn fix(title: &str, uri: &Uri, diagnostic: Option<&Diagnostic>, edits: Vec<TextEdit>) -> CodeActionOrCommand {
    let mut changes = HashMap::new();
    changes.insert(uri.clone(), edits);
    CodeActionOrCommand::CodeAction(CodeAction {
        title: title.to_string(),
        kind: Some(CodeActionKind::QUICKFIX),
        diagnostics: diagnostic.map(|item| vec![item.clone()]),
        edit: Some(WorkspaceEdit { changes: Some(changes), ..WorkspaceEdit::default() }),
        ..CodeAction::default()
    })
}

fn insert_at(file: &FileData, offset: usize, text: &str) -> TextEdit {
    TextEdit { range: to_range(file, Span::new(offset, offset)), new_text: text.to_string() }
}

fn code_of(diagnostic: &Diagnostic) -> String {
    match &diagnostic.code {
        Some(NumberOrString::String(text)) => text.clone(),
        Some(NumberOrString::Number(number)) => number.to_string(),
        None => String::new(),
    }
}

pub fn code_actions(state: &State, params: CodeActionParams) -> Option<Vec<CodeActionOrCommand>> {
    let path = uri_to_path(&params.text_document.uri)?;
    let file = state.index.get(&path)?;
    let uri = params.text_document.uri.clone();
    let mut actions = Vec::new();
    for diagnostic in &params.context.diagnostics {
        let code = code_of(diagnostic);
        let start = to_offset(&file, diagnostic.range.start);
        let end = to_offset(&file, diagnostic.range.end);
        let name = file.text.get(start..end).unwrap_or("").to_string();
        match code.as_str() {
            "missing-spdx" | "1878" => {
                let license = state.settings.read().default_license.clone();
                let text = format!("// SPDX-License-Identifier: {}\n", license);
                actions.push(fix("Add SPDX license identifier", &uri, Some(diagnostic), vec![insert_at(&file, 0, &text)]));
            }
            "missing-pragma" | "3420" => {
                let project = state.projects.project_for_file(&path);
                let version = project.settings.versions.first().cloned().unwrap_or_else(|| "^0.8.20".to_string());
                let text = format!("pragma solidity {};\n", version);
                let offset = file.text.find('\n').filter(|_| file.text.starts_with("// SPDX")).map(|at| at + 1).unwrap_or(0);
                let prefix = if offset > 0 { "\n" } else { "" };
                actions.push(fix("Add pragma solidity", &uri, Some(diagnostic), vec![insert_at(&file, offset, &format!("{}{}", prefix, text))]));
            }
            "unused-import" => {
                if let Some(edit) = remove_import_edit(&file, start) {
                    actions.push(fix("Remove unused import", &uri, Some(diagnostic), vec![edit]));
                }
            }
            "7576" | "9582" | "9553" => add_import_actions(state, &path, &file, &uri, diagnostic, &name, &mut actions),
            "4937" => {
                if let Some(at) = header_end(&file, start) {
                    actions.push(fix("Add 'public' visibility", &uri, Some(diagnostic), vec![insert_at(&file, at, " public")]));
                }
            }
            "2018" => {
                let wanted = if diagnostic.message.contains("to pure") { "pure" } else { "view" };
                if let Some(at) = header_end(&file, start) {
                    actions.push(fix(&format!("Add '{}'", wanted), &uri, Some(diagnostic), vec![insert_at(&file, at, &format!(" {}", wanted))]));
                }
            }
            "4334" | "9456" => {
                if let Some(at) = header_end(&file, start) {
                    actions.push(fix("Add 'override'", &uri, Some(diagnostic), vec![insert_at(&file, at, " override")]));
                }
            }
            "3656" => {
                if let Some(index) = contract_at(&file, start) {
                    let symbol_start = file.symbols[index].span.start as usize;
                    actions.push(fix("Mark contract as abstract", &uri, Some(diagnostic), vec![insert_at(&file, symbol_start, "abstract ")]));
                    if let Some(action) = implement_action(state, &file, &uri, index, diagnostic) {
                        actions.push(action);
                    }
                }
            }
            _ => {}
        }
        if diagnostic.message.contains("Data location must be") {
            for location in ["memory", "calldata"] {
                actions.push(fix(&format!("Add '{}'", location), &uri, Some(diagnostic), vec![insert_at(&file, end, &format!(" {}", location))]));
            }
        }
    }
    let cursor = to_offset(&file, params.range.start);
    if let Some(action) = natspec_action(&file, &uri, cursor) {
        actions.push(action);
    }
    Some(actions)
}

fn natspec_action(file: &FileData, uri: &Uri, cursor: usize) -> Option<CodeActionOrCommand> {
    let symbol = file.symbols.iter().find(|symbol| {
        symbol.doc.is_none()
            && symbol.name_span.contains(cursor)
            && (symbol.kind.is_contract_like() || symbol.kind.is_function_like() || matches!(symbol.kind, SymbolKind::Event | SymbolKind::Error))
    })?;
    let start = symbol.span.start as usize;
    let line_start = file.text[..start].rfind('\n').map(|at| at + 1).unwrap_or(0);
    let indent: String = file.text[line_start..start].chars().take_while(|item| item.is_whitespace()).collect();
    let mut lines = vec![format!("{}/// @notice ", indent)];
    for parameter in &symbol.parameters {
        if let Some(name) = &parameter.name {
            lines.push(format!("{}/// @param {} ", indent, name));
        }
    }
    for (position, _) in symbol.returns.iter().enumerate() {
        lines.push(format!("{}/// @return {} ", indent, if symbol.returns.len() > 1 { format!("value{}", position + 1) } else { String::new() }).trim_end().to_string() + " ");
    }
    let text = format!("{}\n", lines.join("\n"));
    let edit = insert_at(file, line_start, &text);
    let mut action = fix("Generate NatSpec", uri, None, vec![edit]);
    if let CodeActionOrCommand::CodeAction(inner) = &mut action {
        inner.kind = Some(CodeActionKind::REFACTOR);
    }
    Some(action)
}

fn contract_at(file: &FileData, offset: usize) -> Option<usize> {
    file.enclosing_contract(offset).or_else(|| {
        file.symbols
            .iter()
            .position(|symbol| symbol.kind.is_contract_like() && symbol.name_span.contains(offset))
    })
}

fn header_end(file: &FileData, offset: usize) -> Option<usize> {
    let symbol = file
        .symbols
        .iter()
        .filter(|symbol| symbol.kind.is_function_like() && symbol.span.contains(offset))
        .min_by_key(|symbol| symbol.span.end - symbol.span.start)?;
    let text = symbol.span.text(&file.text);
    let header_length = text.find(['{', ';']).unwrap_or(text.len());
    let header = &text[..header_length];
    let after_parameters = header.find(')').map(|at| at + 1)?;
    for word in ["external", "public", "internal", "private"] {
        if let Some(at) = header[after_parameters..].find(word) {
            return Some(symbol.span.start as usize + after_parameters + at + word.len());
        }
    }
    Some(symbol.span.start as usize + after_parameters)
}

fn remove_import_edit(file: &FileData, name_offset: usize) -> Option<TextEdit> {
    for import in &file.imports {
        if !import.span.contains(name_offset) {
            continue;
        }
        if let sol_syntax::ast::ImportKind::Names(names) = &import.kind {
            if names.len() == 1 {
                let text = &file.text;
                let end = import.span.end as usize;
                let end = if text[end..].starts_with('\n') { end + 1 } else { end };
                return Some(TextEdit { range: to_range(file, Span::new(import.span.start as usize, end)), new_text: String::new() });
            }
            let position = names.iter().position(|item| item.name.span.start as usize <= name_offset && name_offset <= item.alias.as_ref().unwrap_or(&item.name).span.end as usize)?;
            let item = &names[position];
            let item_end = item.alias.as_ref().unwrap_or(&item.name).span.end as usize;
            let (from, to) = if position + 1 < names.len() {
                (item.name.span.start as usize, names[position + 1].name.span.start as usize)
            } else {
                (names[position - 1].alias.as_ref().unwrap_or(&names[position - 1].name).span.end as usize, item_end)
            };
            return Some(TextEdit { range: to_range(file, Span::new(from, to)), new_text: String::new() });
        }
    }
    None
}

fn add_import_actions(
    state: &State,
    path: &Path,
    file: &Arc<FileData>,
    uri: &Uri,
    diagnostic: &Diagnostic,
    name: &str,
    actions: &mut Vec<CodeActionOrCommand>,
) {
    if name.is_empty() {
        return;
    }
    let _ = import_insert_offset;
    for candidate in state.index.import_candidates(path, name, true, 8) {
        let title = format!("Import '{}' from \"{}\"", candidate.name, candidate.from_text);
        actions.push(fix(&title, uri, Some(diagnostic), vec![insert_at(file, candidate.offset, &candidate.insert_text)]));
    }
}

fn implement_action(state: &State, file: &Arc<FileData>, uri: &Uri, contract_index: usize, diagnostic: &Diagnostic) -> Option<CodeActionOrCommand> {
    let contract = file.target_of(contract_index);
    let order = state.index.linearized(&contract);
    let mut implemented = rustc_hash::FxHashSet::default();
    let mut missing = Vec::new();
    for item in &order {
        let (member_file, index) = state.index.file_and_symbol(item)?;
        for member in member_file.all_members(index) {
            let symbol = &member_file.symbols[member];
            if symbol.kind != SymbolKind::Function {
                continue;
            }
            let key = format!("{}:{}", symbol.name, symbol.parameters.len());
            let text = symbol.span.text(&member_file.text);
            let has_body = text.find(['{', ';']).map(|at| text.as_bytes()[at] == b'{').unwrap_or(false);
            if has_body {
                implemented.insert(key);
            } else if !implemented.contains(&key) {
                missing.push((key, stub_text(&member_file, member)));
            }
        }
    }
    let mut seen = rustc_hash::FxHashSet::default();
    let stubs: Vec<String> = missing
        .into_iter()
        .filter(|(key, _)| !implemented.contains(key) && seen.insert(key.clone()))
        .map(|(_, text)| text)
        .collect();
    if stubs.is_empty() {
        return None;
    }
    let body_end = file.symbols[contract_index].span.end as usize;
    let insert_offset = file.text[..body_end].rfind('}')?;
    let text = format!("\n{}\n", stubs.join("\n\n"));
    Some(fix("Implement missing functions", uri, Some(diagnostic), vec![insert_at(file, insert_offset, &text)]))
}

fn stub_text(file: &FileData, index: usize) -> String {
    let symbol = &file.symbols[index];
    let text = symbol.span.text(&file.text);
    let header_end = text.find([';', '{']).unwrap_or(text.len());
    let mut header = text[..header_end].split_whitespace().collect::<Vec<&str>>().join(" ");
    header = header.replace(" virtual", "");
    if !header.contains(" override") {
        match header.find(" returns") {
            Some(at) => header.insert_str(at, " override"),
            None => header.push_str(" override"),
        }
    }
    let _ = path_to_uri;
    format!("    {} {{\n        revert(\"not implemented\");\n    }}", header)
}
