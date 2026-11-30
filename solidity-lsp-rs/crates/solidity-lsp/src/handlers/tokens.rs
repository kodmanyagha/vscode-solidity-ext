use crate::convert::uri_to_path;
use crate::state::State;
use lsp_types::{
    SemanticToken, SemanticTokenModifier, SemanticTokenType, SemanticTokens, SemanticTokensLegend,
    SemanticTokensParams, SemanticTokensResult,
};
use sol_index::model::SymbolKind;

const TYPES: [&str; 15] = [
    "namespace", "class", "interface", "struct", "enum", "enumMember", "type", "function", "method", "macro",
    "event", "error", "variable", "parameter", "property",
];

pub fn semantic_tokens_legend() -> SemanticTokensLegend {
    SemanticTokensLegend {
        token_types: TYPES.iter().map(|name| SemanticTokenType::new(name)).collect(),
        token_modifiers: vec![SemanticTokenModifier::DECLARATION, SemanticTokenModifier::READONLY],
    }
}

fn type_index(kind: SymbolKind, is_member: bool) -> u32 {
    let name = match kind {
        SymbolKind::Contract => "class",
        SymbolKind::Interface => "interface",
        SymbolKind::Library => "namespace",
        SymbolKind::Struct => "struct",
        SymbolKind::Enum => "enum",
        SymbolKind::EnumMember => "enumMember",
        SymbolKind::UserType => "type",
        SymbolKind::Function | SymbolKind::Constructor | SymbolKind::Fallback | SymbolKind::Receive => {
            if is_member { "method" } else { "function" }
        }
        SymbolKind::Modifier => "macro",
        SymbolKind::Event => "event",
        SymbolKind::Error => "error",
        SymbolKind::Parameter => "parameter",
        SymbolKind::LocalVariable | SymbolKind::Constant => "variable",
        SymbolKind::StateVariable | SymbolKind::Field => "property",
    };
    TYPES.iter().position(|item| *item == name).unwrap_or(0) as u32
}

pub fn semantic_tokens(state: &State, params: SemanticTokensParams) -> Option<SemanticTokensResult> {
    let path = uri_to_path(&params.text_document.uri)?;
    let file = state.index.get(&path)?;
    let spans = state.index.semantic_spans(&path);
    let mut data = Vec::with_capacity(spans.len());
    let mut previous_line = 0u32;
    let mut previous_start = 0u32;
    for item in spans {
        let start = file.line_index.position(&file.text, item.span.start as usize);
        let end = file.line_index.position(&file.text, item.span.end as usize);
        if start.line != end.line {
            continue;
        }
        let delta_line = start.line - previous_line;
        let delta_start = if delta_line == 0 { start.column - previous_start } else { start.column };
        let modifiers = (item.is_declaration as u32) | ((item.is_readonly as u32) << 1);
        let is_member = item.has_parent;
        data.push(SemanticToken {
            delta_line,
            delta_start,
            length: end.column - start.column,
            token_type: type_index(item.kind, is_member),
            token_modifiers_bitset: modifiers,
        });
        previous_line = start.line;
        previous_start = start.column;
    }
    Some(SemanticTokensResult::Tokens(SemanticTokens { result_id: None, data }))
}
