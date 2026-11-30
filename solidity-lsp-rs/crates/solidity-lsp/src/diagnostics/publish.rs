use crate::convert::{path_to_uri, to_range};
use crate::state::State;
use lsp_types::{
    Diagnostic, DiagnosticRelatedInformation, DiagnosticSeverity, DiagnosticTag, Location, NumberOrString,
    PublishDiagnosticsParams,
};
use sol_index::queries::{Inspection, Severity};
use sol_solc::{DiagnosticLevel, SolcDiagnostic};
use std::path::Path;

fn solc_to_lsp(state: &State, file: &sol_index::file_data::FileData, item: &SolcDiagnostic) -> Diagnostic {
    let span = sol_syntax::Span::new(item.start.min(file.text.len()), item.end.min(file.text.len()).max(item.start.min(file.text.len())));
    let severity = match item.level {
        DiagnosticLevel::Error => DiagnosticSeverity::ERROR,
        DiagnosticLevel::Warning => DiagnosticSeverity::WARNING,
        DiagnosticLevel::Info => DiagnosticSeverity::INFORMATION,
    };
    let related: Vec<DiagnosticRelatedInformation> = item
        .related
        .iter()
        .filter_map(|related| {
            let other = state.index.get(&related.path)?;
            let span = sol_syntax::Span::new(related.start.min(other.text.len()), related.end.min(other.text.len()));
            Some(DiagnosticRelatedInformation {
                location: Location { uri: path_to_uri(&related.path)?, range: to_range(&other, span) },
                message: related.message.clone(),
            })
        })
        .collect();
    Diagnostic {
        range: to_range(file, span),
        severity: Some(severity),
        code: item.code.clone().map(NumberOrString::String),
        source: Some("solc".to_string()),
        message: item.message.clone(),
        related_information: if related.is_empty() { None } else { Some(related) },
        ..Diagnostic::default()
    }
}

fn inspection_to_lsp(file: &sol_index::file_data::FileData, item: &Inspection) -> Diagnostic {
    let severity = match item.severity {
        Severity::Error => DiagnosticSeverity::ERROR,
        Severity::Warning => DiagnosticSeverity::WARNING,
        Severity::Information => DiagnosticSeverity::INFORMATION,
        Severity::Hint => DiagnosticSeverity::HINT,
    };
    Diagnostic {
        range: to_range(file, item.span),
        severity: Some(severity),
        code: Some(NumberOrString::String(item.code.to_string())),
        source: Some("solidity-lsp".to_string()),
        message: item.message.clone(),
        tags: if item.is_unnecessary { Some(vec![DiagnosticTag::UNNECESSARY]) } else { None },
        ..Diagnostic::default()
    }
}

fn overlaps(left: &Diagnostic, right: &Diagnostic) -> bool {
    let before = |a: &lsp_types::Position, b: &lsp_types::Position| (a.line, a.character) <= (b.line, b.character);
    before(&left.range.start, &right.range.end) && before(&right.range.start, &left.range.end)
}

pub fn collect_diagnostics(state: &State, path: &Path) -> Vec<Diagnostic> {
    let Some(file) = state.index.get(path) else { return Vec::new() };
    let mut from_solc: Vec<Diagnostic> = Vec::new();
    let mut seen = rustc_hash::FxHashSet::default();
    for diagnostics in state.solc_by_entry.lock().values() {
        for item in diagnostics.iter().filter(|item| item.path == path) {
            if seen.insert((item.start, item.end, item.message.clone())) {
                from_solc.push(solc_to_lsp(state, &file, item));
            }
        }
    }
    let show_unused = state.settings.read().unused_hints;
    let solc_errors: Vec<&Diagnostic> =
        from_solc.iter().filter(|item| item.severity == Some(DiagnosticSeverity::ERROR)).collect();
    let mut result: Vec<Diagnostic> = Vec::new();
    for inspection in state.index.inspections(path) {
        if inspection.is_unnecessary && !show_unused {
            continue;
        }
        let converted = inspection_to_lsp(&file, &inspection);
        let duplicate = solc_errors.iter().any(|error| overlaps(&converted, error));
        let is_error_like = converted.severity == Some(DiagnosticSeverity::ERROR);
        if is_error_like && duplicate {
            continue;
        }
        if inspection.code == "missing-spdx" || inspection.code == "missing-pragma" {
            let solc_knows = from_solc.iter().any(|item| matches!(&item.code, Some(NumberOrString::String(code)) if code == "1878" || code == "3420"));
            if solc_knows {
                continue;
            }
        }
        result.push(converted);
    }
    result.extend(from_solc);
    result
}

pub fn publish_file(state: &State, path: &Path) {
    let Some(uri) = path_to_uri(path) else {
        tracing::warn!("cannot make a uri for {}", path.display());
        return;
    };
    let diagnostics = collect_diagnostics(state, path);
    let mut published = state.published.lock();
    if diagnostics.is_empty() {
        if !published.remove(path) {
            return;
        }
    } else {
        published.insert(path.to_path_buf());
    }
    drop(published);
    let params = PublishDiagnosticsParams { uri, diagnostics, version: None };
    state.notify("textDocument/publishDiagnostics", serde_json::to_value(params).unwrap_or_default());
}
