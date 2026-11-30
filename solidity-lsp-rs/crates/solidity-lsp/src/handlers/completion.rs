use super::locate;
use crate::convert::to_range;
use crate::state::State;
use lsp_types::{
    CompletionItem, CompletionItemKind, CompletionParams, CompletionResponse, CompletionTextEdit, Documentation,
    InsertTextFormat, MarkupContent, MarkupKind, Range, TextEdit,
};
use sol_index::queries::{CompletionItem as IndexItem, CompletionKind};
use sol_syntax::Span;

fn kind_of(kind: CompletionKind) -> CompletionItemKind {
    match kind {
        CompletionKind::Contract => CompletionItemKind::CLASS,
        CompletionKind::Interface => CompletionItemKind::INTERFACE,
        CompletionKind::Library => CompletionItemKind::MODULE,
        CompletionKind::Function => CompletionItemKind::FUNCTION,
        CompletionKind::Modifier => CompletionItemKind::METHOD,
        CompletionKind::Event => CompletionItemKind::EVENT,
        CompletionKind::Error => CompletionItemKind::STRUCT,
        CompletionKind::Struct => CompletionItemKind::STRUCT,
        CompletionKind::Enum => CompletionItemKind::ENUM,
        CompletionKind::EnumMember => CompletionItemKind::ENUM_MEMBER,
        CompletionKind::Field => CompletionItemKind::FIELD,
        CompletionKind::Variable => CompletionItemKind::VARIABLE,
        CompletionKind::Constant => CompletionItemKind::CONSTANT,
        CompletionKind::Keyword => CompletionItemKind::KEYWORD,
        CompletionKind::Snippet => CompletionItemKind::SNIPPET,
        CompletionKind::File => CompletionItemKind::FILE,
        CompletionKind::Folder => CompletionItemKind::FOLDER,
        CompletionKind::Module => CompletionItemKind::MODULE,
        CompletionKind::TypeName => CompletionItemKind::TYPE_PARAMETER,
        CompletionKind::Property => CompletionItemKind::PROPERTY,
    }
}

pub fn completion(state: &State, params: CompletionParams) -> Option<CompletionResponse> {
    let (path, file, offset) = locate(state, &params.text_document_position)?;
    let items = state.index.complete(&path, offset);
    let segment_start = {
        let before = &file.text[..offset];
        before.rfind(['/', '"', '\'']).map(|index| index + 1).unwrap_or(offset)
    };
    let converted: Vec<CompletionItem> = items.into_iter().map(|item| convert(&file, item, segment_start, offset)).collect();
    Some(CompletionResponse::Array(converted))
}

fn convert(file: &sol_index::file_data::FileData, item: IndexItem, segment_start: usize, offset: usize) -> CompletionItem {
    let is_path = matches!(item.kind, CompletionKind::File | CompletionKind::Folder);
    let text_edit = if is_path {
        let range: Range = to_range(file, Span::new(segment_start, offset));
        Some(CompletionTextEdit::Edit(TextEdit { range, new_text: item.label.clone() }))
    } else {
        None
    };
    let additional: Vec<TextEdit> = item
        .extra_edits
        .iter()
        .map(|(at, text)| TextEdit { range: to_range(file, Span::new(*at, *at)), new_text: text.clone() })
        .collect();
    CompletionItem {
        label: item.label.clone(),
        kind: Some(kind_of(item.kind)),
        detail: item.detail,
        documentation: item.documentation.map(|text| Documentation::MarkupContent(MarkupContent { kind: MarkupKind::Markdown, value: text })),
        insert_text: if text_edit.is_some() { None } else { item.insert_text },
        insert_text_format: if item.is_snippet { Some(InsertTextFormat::SNIPPET) } else { None },
        text_edit,
        sort_text: Some(format!("{}{}", item.sort_group, item.label)),
        additional_text_edits: if additional.is_empty() { None } else { Some(additional) },
        command: if item.kind == CompletionKind::Folder {
            Some(lsp_types::Command { title: "".to_string(), command: "editor.action.triggerSuggest".to_string(), arguments: None })
        } else {
            None
        },
        ..CompletionItem::default()
    }
}
