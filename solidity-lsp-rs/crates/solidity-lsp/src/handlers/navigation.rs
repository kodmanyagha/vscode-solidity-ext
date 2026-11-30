use super::locate;
use crate::convert::{to_lsp_location, to_range};
use crate::state::State;
use lsp_types::request::{GotoImplementationParams, GotoTypeDefinitionParams};
use lsp_types::{
    DocumentHighlight, DocumentHighlightKind, DocumentHighlightParams, FoldingRange, FoldingRangeKind,
    FoldingRangeParams, GotoDefinitionParams, GotoDefinitionResponse, Location, ReferenceParams,
};
use sol_index::queries::Location as IndexLocation;

fn answer(state: &State, locations: Vec<IndexLocation>) -> Option<GotoDefinitionResponse> {
    let converted: Vec<Location> = locations.iter().filter_map(|item| to_lsp_location(&state.index, item)).collect();
    if converted.is_empty() {
        return None;
    }
    Some(GotoDefinitionResponse::Array(converted))
}

pub fn definition(state: &State, params: GotoDefinitionParams) -> Option<GotoDefinitionResponse> {
    let (path, _, offset) = locate(state, &params.text_document_position_params)?;
    answer(state, state.index.definition(&path, offset))
}

pub fn type_definition(state: &State, params: GotoTypeDefinitionParams) -> Option<GotoDefinitionResponse> {
    let (path, _, offset) = locate(state, &params.text_document_position_params)?;
    answer(state, state.index.type_definition(&path, offset))
}

pub fn implementation(state: &State, params: GotoImplementationParams) -> Option<GotoDefinitionResponse> {
    let (path, _, offset) = locate(state, &params.text_document_position_params)?;
    answer(state, state.index.implementations(&path, offset))
}

pub fn references(state: &State, params: ReferenceParams) -> Option<Vec<Location>> {
    let (path, _, offset) = locate(state, &params.text_document_position)?;
    let found = state.index.references(&path, offset, params.context.include_declaration);
    Some(found.iter().filter_map(|item| to_lsp_location(&state.index, item)).collect())
}

pub fn highlights(state: &State, params: DocumentHighlightParams) -> Option<Vec<DocumentHighlight>> {
    let (path, file, offset) = locate(state, &params.text_document_position_params)?;
    let found = state.index.highlights(&path, offset);
    Some(
        found
            .into_iter()
            .map(|(span, is_declaration)| DocumentHighlight {
                range: to_range(&file, span),
                kind: Some(if is_declaration { DocumentHighlightKind::WRITE } else { DocumentHighlightKind::READ }),
            })
            .collect(),
    )
}

pub fn folding_ranges(state: &State, params: FoldingRangeParams) -> Option<Vec<FoldingRange>> {
    let path = crate::convert::uri_to_path(&params.text_document.uri)?;
    let ranges = state.index.folding_ranges(&path);
    Some(
        ranges
            .into_iter()
            .map(|range| FoldingRange {
                start_line: range.start_line,
                start_character: None,
                end_line: range.end_line,
                end_character: None,
                kind: if range.is_comment { Some(FoldingRangeKind::Comment) } else { None },
                collapsed_text: None,
            })
            .collect(),
    )
}
