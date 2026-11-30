use super::expression::Expression;
use super::item::Parameter;
use super::name::Name;
use crate::span::Span;

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Block {
    pub statements: Vec<Statement>,
    pub unchecked: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CatchClause {
    pub name: Option<Name>,
    pub parameters: Vec<Parameter>,
    pub body: Block,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    Block(Block),
    Declaration { variables: Vec<Option<Parameter>>, value: Option<Expression>, span: Span },
    Expression(Expression),
    If { condition: Expression, then: Box<Statement>, otherwise: Option<Box<Statement>>, span: Span },
    For { init: Option<Box<Statement>>, condition: Option<Expression>, step: Option<Expression>, body: Box<Statement>, span: Span },
    While { condition: Expression, body: Box<Statement>, span: Span },
    DoWhile { body: Box<Statement>, condition: Expression, span: Span },
    Return { value: Option<Expression>, span: Span },
    Emit { call: Expression, span: Span },
    Revert { call: Option<Expression>, span: Span },
    Try { call: Expression, returns: Vec<Parameter>, body: Block, catches: Vec<CatchClause>, span: Span },
    Assembly { span: Span },
    Break(Span),
    Continue(Span),
    Broken(Span),
}

impl Statement {
    pub fn span(&self) -> Span {
        match self {
            Statement::Block(block) => block.span,
            Statement::Expression(expression) => expression.span(),
            Statement::Declaration { span, .. }
            | Statement::If { span, .. }
            | Statement::For { span, .. }
            | Statement::While { span, .. }
            | Statement::DoWhile { span, .. }
            | Statement::Return { span, .. }
            | Statement::Emit { span, .. }
            | Statement::Revert { span, .. }
            | Statement::Try { span, .. }
            | Statement::Assembly { span } => *span,
            Statement::Break(span) | Statement::Continue(span) | Statement::Broken(span) => *span,
        }
    }
}
