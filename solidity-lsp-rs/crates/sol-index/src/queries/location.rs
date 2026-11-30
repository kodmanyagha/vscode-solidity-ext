use sol_syntax::Span;
use std::path::Path;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq)]
pub struct Location {
    pub path: Arc<Path>,
    pub span: Span,
}
