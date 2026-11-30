use crate::convert::{path_to_uri, to_range, uri_to_path};
use crate::state::State;
use lsp_types::{DocumentLink, DocumentLinkParams};

pub fn document_links(state: &State, params: DocumentLinkParams) -> Option<Vec<DocumentLink>> {
    let path = uri_to_path(&params.text_document.uri)?;
    let file = state.index.get(&path)?;
    let mut links = Vec::new();
    for import in &file.imports {
        let Some(target) = state.index.resolve_import_path(&path, &import.path) else { continue };
        links.push(DocumentLink {
            range: to_range(&file, import.path_span),
            target: path_to_uri(&target),
            tooltip: Some(target.display().to_string()),
            data: None,
        });
    }
    Some(links)
}
