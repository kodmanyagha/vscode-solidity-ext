use super::locate;
use crate::state::State;
use lsp_types::{
    Documentation, MarkupContent, MarkupKind, ParameterInformation, ParameterLabel, SignatureHelp,
    SignatureHelpParams, SignatureInformation,
};

pub fn signature_help(state: &State, params: SignatureHelpParams) -> Option<SignatureHelp> {
    let (path, _, offset) = locate(state, &params.text_document_position_params)?;
    let info = state.index.signature_help(&path, offset)?;
    let parameters: Vec<ParameterInformation> = info
        .parameters
        .iter()
        .map(|(from, to)| ParameterInformation { label: ParameterLabel::LabelOffsets([*from, *to]), documentation: None })
        .collect();
    let documentation = info
        .documentation
        .map(|text| Documentation::MarkupContent(MarkupContent { kind: MarkupKind::Markdown, value: text }));
    Some(SignatureHelp {
        signatures: vec![SignatureInformation {
            label: info.label,
            documentation,
            parameters: Some(parameters),
            active_parameter: Some(info.active as u32),
        }],
        active_signature: Some(0),
        active_parameter: Some(info.active as u32),
    })
}
