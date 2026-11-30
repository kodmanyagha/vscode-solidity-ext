use crate::span::Span;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Name {
    pub text: String,
    pub span: Span,
}
