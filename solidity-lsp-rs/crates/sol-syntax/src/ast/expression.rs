use super::name::Name;
use super::type_name::TypeName;
use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct NamedArgument {
    pub name: Name,
    pub value: Expression,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    Name(Name),
    Number(Span),
    Text(Span),
    Bool(Span),
    Member { object: Box<Expression>, member: Name, span: Span },
    Call { callee: Box<Expression>, arguments: Vec<Expression>, named: Vec<NamedArgument>, options: Vec<NamedArgument>, span: Span },
    Index { object: Box<Expression>, index: Option<Box<Expression>>, end: Option<Box<Expression>>, span: Span },
    Unary { operator: String, operand: Box<Expression>, span: Span },
    Binary { left: Box<Expression>, operator: String, right: Box<Expression>, span: Span },
    Assign { left: Box<Expression>, operator: String, right: Box<Expression>, span: Span },
    Conditional { condition: Box<Expression>, then: Box<Expression>, otherwise: Box<Expression>, span: Span },
    Tuple { items: Vec<Option<Expression>>, span: Span },
    New { type_name: TypeName, span: Span },
    Type { type_name: TypeName, span: Span },
    Missing(Span),
}

impl Expression {
    pub fn span(&self) -> Span {
        match self {
            Expression::Name(name) => name.span,
            Expression::Number(span) | Expression::Text(span) | Expression::Bool(span) | Expression::Missing(span) => *span,
            Expression::Member { span, .. }
            | Expression::Call { span, .. }
            | Expression::Index { span, .. }
            | Expression::Unary { span, .. }
            | Expression::Binary { span, .. }
            | Expression::Assign { span, .. }
            | Expression::Conditional { span, .. }
            | Expression::Tuple { span, .. }
            | Expression::New { span, .. }
            | Expression::Type { span, .. } => *span,
        }
    }
}
