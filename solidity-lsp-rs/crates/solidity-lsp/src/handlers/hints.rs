use crate::convert::{path_to_uri, to_offset, to_range, uri_to_path};
use crate::state::State;
use lsp_types::{
    CodeLens, CodeLensParams, Command, InlayHint, InlayHintKind, InlayHintLabel, InlayHintParams, Position,
};

pub fn inlay_hints(state: &State, params: InlayHintParams) -> Option<Vec<InlayHint>> {
    if !state.settings.read().inlay_hints {
        return Some(Vec::new());
    }
    let path = uri_to_path(&params.text_document.uri)?;
    let file = state.index.get(&path)?;
    let start = to_offset(&file, params.range.start);
    let end = to_offset(&file, params.range.end);
    let hints = state.index.inlay_hints(&path, start, end);
    Some(
        hints
            .into_iter()
            .map(|hint| {
                let range = to_range(&file, sol_syntax::Span::new(hint.offset, hint.offset));
                InlayHint {
                    position: range.start,
                    label: InlayHintLabel::String(hint.label),
                    kind: Some(InlayHintKind::PARAMETER),
                    text_edits: None,
                    tooltip: None,
                    padding_left: Some(false),
                    padding_right: Some(true),
                    data: None,
                }
            })
            .collect(),
    )
}

pub fn code_lenses(state: &State, params: CodeLensParams) -> Option<Vec<CodeLens>> {
    if !state.settings.read().code_lens {
        return Some(Vec::new());
    }
    let path = uri_to_path(&params.text_document.uri)?;
    let file = state.index.get(&path)?;
    let uri = path_to_uri(&path)?;
    let mut lenses = Vec::new();
    for lens in state.index.lenses(&path) {
        let range = to_range(&file, lens.span);
        let title = if lens.count == 1 { "1 reference".to_string() } else { format!("{} references", lens.count) };
        let position: Position = range.start;
        lenses.push(CodeLens {
            range,
            command: Some(Command {
                title,
                command: "solidity.showReferences".to_string(),
                arguments: Some(vec![
                    serde_json::json!(uri.as_str()),
                    serde_json::json!({ "line": position.line, "character": position.character }),
                ]),
            }),
            data: None,
        });
    }
    for contract in file.contract_indexes() {
        let symbol = &file.symbols[contract];
        if symbol.kind != sol_index::model::SymbolKind::Contract || symbol.is_abstract {
            continue;
        }
        lenses.push(CodeLens {
            range: to_range(&file, symbol.name_span),
            command: Some(Command {
                title: "Compile & Deploy".to_string(),
                command: "solidity.openDeploy".to_string(),
                arguments: Some(vec![serde_json::json!(uri.as_str()), serde_json::json!(symbol.name)]),
            }),
            data: None,
        });
    }
    lenses.extend(gas_lenses(state, &path, &file));
    Some(lenses)
}

pub fn kind_name(kind: sol_index::model::SymbolKind) -> &'static str {
    sol_index::queries::kind_title(kind)
}

fn format_gas(text: &str) -> String {
    if text == "infinite" {
        return "unbounded".to_string();
    }
    let digits: Vec<char> = text.chars().collect();
    let mut result = String::new();
    for (position, digit) in digits.iter().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            result.push(',');
        }
        result.push(*digit);
    }
    result
}

pub fn gas_lenses(state: &State, path: &std::path::Path, file: &sol_index::file_data::FileData) -> Vec<CodeLens> {
    let mut lenses = Vec::new();
    let artifacts = state.artifacts.lock();
    let contracts: Vec<&sol_solc::CompiledContract> =
        artifacts.values().flatten().filter(|item| item.path == path).collect();
    if contracts.is_empty() {
        return lenses;
    }
    for (index, symbol) in file.symbols.iter().enumerate() {
        if symbol.kind != sol_index::model::SymbolKind::Function {
            continue;
        }
        let Some(parent) = symbol.parent else { continue };
        let contract_name = &file.symbols[parent].name;
        let Some(contract) = contracts.iter().find(|item| &item.name == contract_name) else { continue };
        let Some(signature) = state.index.canonical_signature(&file.target_of(index)) else { continue };
        let estimate = ["external", "internal"]
            .iter()
            .find_map(|group| contract.gas_estimates.get(*group).and_then(|section| section.get(&signature)).and_then(|item| item.as_str()));
        if let Some(gas) = estimate {
            lenses.push(CodeLens {
                range: to_range(file, symbol.name_span),
                command: Some(Command { title: format!("gas: {}", format_gas(gas)), command: String::new(), arguments: None }),
                data: None,
            });
        }
    }
    lenses
}
