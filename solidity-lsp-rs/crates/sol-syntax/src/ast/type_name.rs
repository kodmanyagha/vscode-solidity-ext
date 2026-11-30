use super::expression::Expression;
use super::name::Name;
use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub enum TypeName {
    Basic(Name),
    Path(Vec<Name>),
    Mapping { key: Box<TypeName>, key_name: Option<Name>, value: Box<TypeName>, value_name: Option<Name>, span: Span },
    Array { base: Box<TypeName>, length: Option<Box<Expression>>, span: Span },
    Function { span: Span },
    Missing(Span),
}

impl TypeName {
    pub fn span(&self) -> Span {
        match self {
            TypeName::Basic(name) => name.span,
            TypeName::Path(parts) => match (parts.first(), parts.last()) {
                (Some(first), Some(last)) => first.span.join(last.span),
                _ => Span::default(),
            },
            TypeName::Mapping { span, .. } => *span,
            TypeName::Array { span, .. } => *span,
            TypeName::Function { span } => *span,
            TypeName::Missing(span) => *span,
        }
    }
}
