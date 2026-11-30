use super::locate;
use crate::convert::{path_to_uri, to_range};
use crate::state::State;
use lsp_types::{PrepareRenameResponse, RenameParams, TextDocumentPositionParams, TextEdit, Uri, WorkspaceEdit};
use rustc_hash::FxHashMap;
use std::collections::HashMap;

pub fn prepare_rename(state: &State, params: TextDocumentPositionParams) -> Option<PrepareRenameResponse> {
    let (path, file, offset) = locate(state, &params)?;
    let (span, name) = state.index.prepare_rename(&path, offset)?;
    Some(PrepareRenameResponse::RangeWithPlaceholder { range: to_range(&file, span), placeholder: name })
}

pub fn rename(state: &State, params: RenameParams) -> Result<Option<WorkspaceEdit>, String> {
    let Some((path, _, offset)) = locate(state, &params.text_document_position) else { return Ok(None) };
    let edits = state.index.rename(&path, offset, &params.new_name)?;
    let mut grouped: FxHashMap<std::path::PathBuf, Vec<TextEdit>> = FxHashMap::default();
    for edit in edits {
        let Some(file) = state.index.get(&edit.location.path) else { continue };
        grouped
            .entry(edit.location.path.to_path_buf())
            .or_default()
            .push(TextEdit { range: to_range(&file, edit.location.span), new_text: edit.new_text });
    }
    let changes: HashMap<Uri, Vec<TextEdit>> = grouped.into_iter().filter_map(|(path, edits)| Some((path_to_uri(&path)?, edits))).collect();
    Ok(Some(WorkspaceEdit { changes: Some(changes), ..WorkspaceEdit::default() }))
}
