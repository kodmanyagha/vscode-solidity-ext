mod actions;
mod commands;
mod completion;
mod format;
mod hints;
mod hover;
mod links;
mod navigation;
mod rename;
mod signature;
mod symbols;
mod tokens;

pub use actions::code_actions;
pub use commands::execute_command;
pub use completion::completion;
pub use format::{format_document, format_range};
pub use hints::{code_lenses, inlay_hints, kind_name};
pub use hover::hover;
pub use links::document_links;
pub use navigation::{definition, folding_ranges, highlights, implementation, references, type_definition};
pub use rename::{prepare_rename, rename};
pub use signature::signature_help;
pub use symbols::{document_symbols, workspace_symbols};
pub use tokens::{semantic_tokens, semantic_tokens_legend};

use crate::convert::{to_offset, uri_to_path};
use crate::state::State;
use lsp_types::TextDocumentPositionParams;
use sol_index::file_data::FileData;
use std::path::PathBuf;
use std::sync::Arc;

pub fn locate(state: &State, params: &TextDocumentPositionParams) -> Option<(PathBuf, Arc<FileData>, usize)> {
    let path = uri_to_path(&params.text_document.uri)?;
    let file = state.index.get(&path)?;
    let offset = to_offset(&file, params.position);
    Some((path, file, offset))
}
