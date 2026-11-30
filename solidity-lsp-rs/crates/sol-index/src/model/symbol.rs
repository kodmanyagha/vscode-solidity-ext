use sol_syntax::ast::{Name, TypeName};
use sol_syntax::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymbolKind {
    Contract,
    Interface,
    Library,
    Function,
    Modifier,
    Constructor,
    Fallback,
    Receive,
    Event,
    Error,
    Struct,
    Enum,
    EnumMember,
    Field,
    StateVariable,
    Constant,
    LocalVariable,
    Parameter,
    UserType,
}

impl SymbolKind {
    pub fn is_contract_like(self) -> bool {
        matches!(self, SymbolKind::Contract | SymbolKind::Interface | SymbolKind::Library)
    }

    pub fn is_function_like(self) -> bool {
        matches!(
            self,
            SymbolKind::Function
                | SymbolKind::Modifier
                | SymbolKind::Constructor
                | SymbolKind::Fallback
                | SymbolKind::Receive
        )
    }

    pub fn is_local(self) -> bool {
        matches!(self, SymbolKind::LocalVariable | SymbolKind::Parameter)
    }

    pub fn is_type(self) -> bool {
        self.is_contract_like() || matches!(self, SymbolKind::Struct | SymbolKind::Enum | SymbolKind::UserType)
    }
}

#[derive(Debug, Clone)]
pub struct ParameterInfo {
    pub name: Option<String>,
    pub type_text: String,
}

#[derive(Debug, Clone)]
pub struct Symbol {
    pub name: String,
    pub kind: SymbolKind,
    pub name_span: Span,
    pub span: Span,
    pub parent: Option<usize>,
    pub type_name: Option<TypeName>,
    pub returns: Vec<TypeName>,
    pub parameters: Vec<ParameterInfo>,
    pub bases: Vec<Vec<Name>>,
    pub visibility: Option<String>,
    pub mutability: Option<String>,
    pub is_abstract: bool,
    pub doc: Option<Span>,
}

impl Symbol {
    pub fn new(name: &Name, kind: SymbolKind, span: Span) -> Symbol {
        Symbol {
            name: name.text.clone(),
            kind,
            name_span: name.span,
            span,
            parent: None,
            type_name: None,
            returns: Vec::new(),
            parameters: Vec::new(),
            bases: Vec::new(),
            visibility: None,
            mutability: None,
            is_abstract: false,
            doc: None,
        }
    }
}
