use crate::convert::{path_to_uri, to_lsp_location, to_range, uri_to_path};
use crate::state::State;
use lsp_types::{
    DocumentSymbol, DocumentSymbolParams, DocumentSymbolResponse, SymbolInformation, SymbolKind,
    WorkspaceSymbolParams, WorkspaceSymbolResponse,
};
use sol_index::file_data::FileData;
use sol_index::model::SymbolKind as Kind;
use sol_index::queries::DocumentSymbol as IndexSymbol;

fn kind_of(kind: Kind, is_member: bool) -> SymbolKind {
    match kind {
        Kind::Contract => SymbolKind::CLASS,
        Kind::Interface => SymbolKind::INTERFACE,
        Kind::Library => SymbolKind::MODULE,
        Kind::Function => if is_member { SymbolKind::METHOD } else { SymbolKind::FUNCTION },
        Kind::Modifier => SymbolKind::METHOD,
        Kind::Constructor => SymbolKind::CONSTRUCTOR,
        Kind::Fallback | Kind::Receive => SymbolKind::METHOD,
        Kind::Event => SymbolKind::EVENT,
        Kind::Error => SymbolKind::STRUCT,
        Kind::Struct | Kind::UserType => SymbolKind::STRUCT,
        Kind::Enum => SymbolKind::ENUM,
        Kind::EnumMember => SymbolKind::ENUM_MEMBER,
        Kind::Field => SymbolKind::FIELD,
        Kind::StateVariable => SymbolKind::FIELD,
        Kind::Constant => SymbolKind::CONSTANT,
        Kind::LocalVariable | Kind::Parameter => SymbolKind::VARIABLE,
    }
}

#[allow(deprecated)]
fn convert(file: &FileData, symbol: IndexSymbol, is_member: bool) -> DocumentSymbol {
    let children: Vec<DocumentSymbol> = symbol.children.into_iter().map(|child| convert(file, child, true)).collect();
    DocumentSymbol {
        name: symbol.name,
        detail: if symbol.detail.is_empty() { None } else { Some(symbol.detail) },
        kind: kind_of(symbol.kind, is_member),
        tags: None,
        deprecated: None,
        range: to_range(file, symbol.span),
        selection_range: to_range(file, symbol.name_span),
        children: if children.is_empty() { None } else { Some(children) },
    }
}

pub fn document_symbols(state: &State, params: DocumentSymbolParams) -> Option<DocumentSymbolResponse> {
    let path = uri_to_path(&params.text_document.uri)?;
    let file = state.index.get(&path)?;
    let symbols = state.index.document_symbols(&path);
    Some(DocumentSymbolResponse::Nested(symbols.into_iter().map(|item| convert(&file, item, false)).collect()))
}

#[allow(deprecated)]
pub fn workspace_symbols(state: &State, params: WorkspaceSymbolParams) -> Option<WorkspaceSymbolResponse> {
    let found = state.index.workspace_symbols(&params.query);
    let items: Vec<SymbolInformation> = found
        .into_iter()
        .filter_map(|item| {
            let location = to_lsp_location(&state.index, &item.location)?;
            let _ = path_to_uri;
            Some(SymbolInformation {
                name: item.name,
                kind: kind_of(item.kind, item.container.is_some()),
                tags: None,
                deprecated: None,
                location,
                container_name: item.container,
            })
        })
        .collect();
    Some(WorkspaceSymbolResponse::Flat(items))
}
