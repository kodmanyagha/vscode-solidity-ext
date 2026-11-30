use crate::model::{Target, Ty};
use sol_syntax::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UseKind {
    Declaration,
    Reference,
    ImportPath,
    Alias,
}

#[derive(Debug, Clone)]
pub struct ResolvedUse {
    pub span: Span,
    pub kind: UseKind,
    pub target: Option<Target>,
}

#[derive(Debug, Clone)]
pub struct CallRecord {
    pub target: Target,
    pub span: Span,
    pub arguments: Vec<Span>,
}

#[derive(Debug, Default)]
pub struct Analysis {
    pub uses: Vec<ResolvedUse>,
    pub calls: Vec<CallRecord>,
}

impl Analysis {
    pub fn use_at(&self, offset: usize) -> Option<&ResolvedUse> {
        self.uses
            .iter()
            .filter(|item| item.span.contains(offset) && !item.span.is_empty())
            .min_by_key(|item| item.span.end - item.span.start)
    }
}

#[derive(Debug, Clone)]
pub struct LocalVar {
    pub name: String,
    pub target: Target,
    pub ty: Ty,
}

#[derive(Debug, Clone, Default)]
pub struct Captured {
    pub locals: Vec<LocalVar>,
    pub contract: Option<Target>,
}
