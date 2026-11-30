use crate::model::{ParameterInfo, Symbol, SymbolKind};
use sol_syntax::ast::*;
use sol_syntax::Span;

pub struct SymbolBuilder<'a> {
    source: &'a str,
    pub symbols: Vec<Symbol>,
}

impl<'a> SymbolBuilder<'a> {
    pub fn new(source: &'a str) -> SymbolBuilder<'a> {
        SymbolBuilder { source, symbols: Vec::new() }
    }

    fn add(&mut self, symbol: Symbol, parent: Option<usize>) -> usize {
        let mut symbol = symbol;
        symbol.parent = parent;
        self.symbols.push(symbol);
        self.symbols.len() - 1
    }

    fn parameter_infos(&self, parameters: &[Parameter]) -> Vec<ParameterInfo> {
        parameters
            .iter()
            .map(|parameter| ParameterInfo {
                name: parameter.name.as_ref().map(|name| name.text.clone()),
                type_text: parameter.type_name.span().text(self.source).to_string(),
            })
            .collect()
    }

    pub fn add_items(&mut self, items: &[Item], parent: Option<usize>) {
        for item in items {
            match item {
                Item::Contract(contract) => self.add_contract(contract, parent),
                Item::Function(function) => self.add_function(function, parent),
                Item::Variable(variable) => self.add_variable(variable, parent),
                Item::Struct(definition) => self.add_struct(definition, parent),
                Item::Enum(definition) => self.add_enum(definition, parent),
                Item::Event(definition) => self.add_event(definition, parent),
                Item::Error(definition) => self.add_error(definition, parent),
                Item::UserType(definition) => {
                    let mut symbol = Symbol::new(&definition.name, SymbolKind::UserType, definition.span);
                    symbol.type_name = Some(definition.underlying.clone());
                    symbol.doc = definition.doc;
                    self.add(symbol, parent);
                }
                Item::Pragma(_) | Item::Import(_) | Item::Using(_) => {}
            }
        }
    }

    fn add_contract(&mut self, contract: &Contract, parent: Option<usize>) {
        let kind = match contract.kind {
            ContractKind::Contract => SymbolKind::Contract,
            ContractKind::Interface => SymbolKind::Interface,
            ContractKind::Library => SymbolKind::Library,
        };
        let mut symbol = Symbol::new(&contract.name, kind, contract.span);
        symbol.bases = contract.bases.iter().map(|base| base.path.clone()).collect();
        symbol.is_abstract = contract.is_abstract;
        symbol.doc = contract.doc;
        let index = self.add(symbol, parent);
        self.add_items(&contract.members, Some(index));
    }

    fn add_function(&mut self, function: &Function, parent: Option<usize>) {
        let (kind, fallback_name) = match function.kind {
            FunctionKind::Function => (SymbolKind::Function, "function"),
            FunctionKind::Constructor => (SymbolKind::Constructor, "constructor"),
            FunctionKind::Modifier => (SymbolKind::Modifier, "modifier"),
            FunctionKind::Fallback => (SymbolKind::Fallback, "fallback"),
            FunctionKind::Receive => (SymbolKind::Receive, "receive"),
        };
        let name = match &function.name {
            Some(name) => name.clone(),
            None => {
                let start = function.span.start as usize;
                Name {
                    text: fallback_name.to_string(),
                    span: Span::new(start, start + fallback_name.len().min(function.span.end as usize - start)),
                }
            }
        };
        let mut symbol = Symbol::new(&name, kind, function.span);
        symbol.parameters = self.parameter_infos(&function.parameters);
        symbol.returns = function.returns.iter().map(|item| item.type_name.clone()).collect();
        symbol.visibility = function.visibility.clone();
        symbol.mutability = function.mutability.clone();
        symbol.doc = function.doc;
        let index = self.add(symbol, parent);
        for parameter in function.parameters.iter().chain(function.returns.iter()) {
            self.add_parameter(parameter, SymbolKind::Parameter, index);
        }
        if let Some(body) = &function.body {
            self.add_block(body, index);
        }
    }

    fn add_parameter(&mut self, parameter: &Parameter, kind: SymbolKind, parent: usize) {
        let Some(name) = &parameter.name else { return };
        let mut symbol = Symbol::new(name, kind, parameter.span);
        symbol.type_name = Some(parameter.type_name.clone());
        self.add(symbol, Some(parent));
    }

    fn add_variable(&mut self, variable: &Variable, parent: Option<usize>) {
        let kind = if variable.is_constant { SymbolKind::Constant } else { SymbolKind::StateVariable };
        let mut symbol = Symbol::new(&variable.name, kind, variable.span);
        symbol.type_name = Some(variable.type_name.clone());
        symbol.visibility = variable.visibility.clone();
        symbol.doc = variable.doc;
        self.add(symbol, parent);
    }

    fn add_struct(&mut self, definition: &StructDef, parent: Option<usize>) {
        let mut symbol = Symbol::new(&definition.name, SymbolKind::Struct, definition.span);
        symbol.doc = definition.doc;
        let index = self.add(symbol, parent);
        for field in &definition.fields {
            self.add_parameter(field, SymbolKind::Field, index);
        }
    }

    fn add_enum(&mut self, definition: &EnumDef, parent: Option<usize>) {
        let mut symbol = Symbol::new(&definition.name, SymbolKind::Enum, definition.span);
        symbol.doc = definition.doc;
        let index = self.add(symbol, parent);
        for value in &definition.values {
            let member = Symbol::new(value, SymbolKind::EnumMember, value.span);
            self.add(member, Some(index));
        }
    }

    fn add_event(&mut self, definition: &EventDef, parent: Option<usize>) {
        let mut symbol = Symbol::new(&definition.name, SymbolKind::Event, definition.span);
        symbol.parameters = self.parameter_infos(&definition.parameters);
        symbol.doc = definition.doc;
        self.add(symbol, parent);
    }

    fn add_error(&mut self, definition: &ErrorDef, parent: Option<usize>) {
        let mut symbol = Symbol::new(&definition.name, SymbolKind::Error, definition.span);
        symbol.parameters = self.parameter_infos(&definition.parameters);
        symbol.doc = definition.doc;
        self.add(symbol, parent);
    }

    fn add_block(&mut self, block: &Block, parent: usize) {
        for statement in &block.statements {
            self.add_statement(statement, parent);
        }
    }

    fn add_statement(&mut self, statement: &Statement, parent: usize) {
        match statement {
            Statement::Block(block) => self.add_block(block, parent),
            Statement::Declaration { variables, .. } => {
                for variable in variables.iter().flatten() {
                    self.add_parameter(variable, SymbolKind::LocalVariable, parent);
                }
            }
            Statement::If { then, otherwise, .. } => {
                self.add_statement(then, parent);
                if let Some(other) = otherwise {
                    self.add_statement(other, parent);
                }
            }
            Statement::For { init, body, .. } => {
                if let Some(init) = init {
                    self.add_statement(init, parent);
                }
                self.add_statement(body, parent);
            }
            Statement::While { body, .. } | Statement::DoWhile { body, .. } => self.add_statement(body, parent),
            Statement::Try { returns, body, catches, .. } => {
                for parameter in returns {
                    self.add_parameter(parameter, SymbolKind::LocalVariable, parent);
                }
                self.add_block(body, parent);
                for catch in catches {
                    for parameter in &catch.parameters {
                        self.add_parameter(parameter, SymbolKind::LocalVariable, parent);
                    }
                    self.add_block(&catch.body, parent);
                }
            }
            _ => {}
        }
    }
}
