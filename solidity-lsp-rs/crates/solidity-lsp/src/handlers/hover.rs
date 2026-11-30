use super::locate;
use crate::convert::to_range;
use crate::state::State;
use lsp_types::{Hover, HoverContents, HoverParams, MarkupContent, MarkupKind};

pub fn hover(state: &State, params: HoverParams) -> Option<Hover> {
    let (path, file, offset) = locate(state, &params.text_document_position_params)?;
    let info = state.index.hover(&path, offset)?;
    Some(Hover {
        contents: HoverContents::Markup(MarkupContent { kind: MarkupKind::Markdown, value: info.markdown }),
        range: Some(to_range(&file, info.span)),
    })
}
