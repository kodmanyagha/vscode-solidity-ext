use super::expression::Expression;
use super::name::Name;
use super::statement::Block;
use super::type_name::TypeName;
use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct Parameter {
    pub type_name: TypeName,
    pub location: Option<String>,
    pub indexed: bool,
    pub name: Option<Name>,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Pragma {
    pub name: String,
    pub value: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportName {
    pub name: Name,
    pub alias: Option<Name>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ImportKind {
    Whole(Option<Name>),
    Names(Vec<ImportName>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Import {
    pub path: String,
    pub path_span: Span,
    pub kind: ImportKind,
    pub span: Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ContractKind {
    Contract,
    Interface,
    Library,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BaseContract {
    pub path: Vec<Name>,
    pub arguments: Vec<Expression>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Contract {
    pub kind: ContractKind,
    pub is_abstract: bool,
    pub name: Name,
    pub bases: Vec<BaseContract>,
    pub members: Vec<Item>,
    pub body_span: Span,
    pub span: Span,
    pub doc: Option<Span>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FunctionKind {
    Function,
    Constructor,
    Modifier,
    Fallback,
    Receive,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModifierCall {
    pub path: Vec<Name>,
    pub arguments: Vec<Expression>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Function {
    pub kind: FunctionKind,
    pub name: Option<Name>,
    pub parameters: Vec<Parameter>,
    pub returns: Vec<Parameter>,
    pub visibility: Option<String>,
    pub mutability: Option<String>,
    pub modifiers: Vec<ModifierCall>,
    pub is_virtual: bool,
    pub overrides: bool,
    pub body: Option<Block>,
    pub span: Span,
    pub doc: Option<Span>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Variable {
    pub type_name: TypeName,
    pub name: Name,
    pub visibility: Option<String>,
    pub is_constant: bool,
    pub is_immutable: bool,
    pub value: Option<Expression>,
    pub span: Span,
    pub doc: Option<Span>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StructDef {
    pub name: Name,
    pub fields: Vec<Parameter>,
    pub span: Span,
    pub doc: Option<Span>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnumDef {
    pub name: Name,
    pub values: Vec<Name>,
    pub span: Span,
    pub doc: Option<Span>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EventDef {
    pub name: Name,
    pub parameters: Vec<Parameter>,
    pub span: Span,
    pub doc: Option<Span>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ErrorDef {
    pub name: Name,
    pub parameters: Vec<Parameter>,
    pub span: Span,
    pub doc: Option<Span>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UserTypeDef {
    pub name: Name,
    pub underlying: TypeName,
    pub span: Span,
    pub doc: Option<Span>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UsingDirective {
    pub library: Vec<Name>,
    pub functions: Vec<Vec<Name>>,
    pub for_type: Option<TypeName>,
    pub is_global: bool,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Pragma(Pragma),
    Import(Import),
    Contract(Contract),
    Function(Function),
    Variable(Variable),
    Struct(StructDef),
    Enum(EnumDef),
    Event(EventDef),
    Error(ErrorDef),
    UserType(UserTypeDef),
    Using(UsingDirective),
}
