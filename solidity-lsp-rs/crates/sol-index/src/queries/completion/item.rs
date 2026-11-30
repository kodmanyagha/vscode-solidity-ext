#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CompletionKind {
    Contract,
    Interface,
    Library,
    Function,
    Modifier,
    Event,
    Error,
    Struct,
    Enum,
    EnumMember,
    Field,
    Variable,
    Constant,
    Keyword,
    Snippet,
    File,
    Folder,
    Module,
    TypeName,
    Property,
}

#[derive(Debug, Clone)]
pub struct CompletionItem {
    pub label: String,
    pub kind: CompletionKind,
    pub detail: Option<String>,
    pub documentation: Option<String>,
    pub insert_text: Option<String>,
    pub is_snippet: bool,
    pub sort_group: u8,
    pub extra_edits: Vec<(usize, String)>,
}

impl CompletionItem {
    pub fn simple(label: &str, kind: CompletionKind) -> CompletionItem {
        CompletionItem {
            label: label.to_string(),
            kind,
            detail: None,
            documentation: None,
            insert_text: None,
            is_snippet: false,
            sort_group: 5,
            extra_edits: Vec::new(),
        }
    }

    pub fn snippet(label: &str, body: &str, detail: &str) -> CompletionItem {
        CompletionItem {
            label: label.to_string(),
            kind: CompletionKind::Snippet,
            detail: Some(detail.to_string()),
            documentation: None,
            insert_text: Some(body.to_string()),
            is_snippet: true,
            sort_group: 7,
            extra_edits: Vec::new(),
        }
    }
}
