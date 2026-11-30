use super::cursor::Parser;
use crate::ast::{Block, CatchClause, Parameter, Statement};
use crate::lexer::TokenKind;
use crate::span::Span;

const LOCATIONS: [&str; 3] = ["memory", "storage", "calldata"];

impl<'a> Parser<'a> {
    pub fn parse_block(&mut self) -> Block {
        let start = self.current().span.start as usize;
        let unchecked = self.is_word("unchecked");
        if unchecked {
            self.advance();
        }
        self.expect_symbol("{");
        let mut statements = Vec::new();
        while !self.is_symbol("}") && !self.at_end() {
            let before = self.position;
            statements.push(self.parse_statement());
            if self.position == before {
                self.error_here("unexpected token");
                self.advance();
            }
        }
        self.expect_symbol("}");
        Block { statements, unchecked, span: self.span_from(start) }
    }

    pub fn parse_statement(&mut self) -> Statement {
        let start = self.current().span.start as usize;
        if self.is_symbol("{") {
            return Statement::Block(self.parse_block());
        }
        if self.is_symbol(";") {
            self.advance();
            return Statement::Block(Block { span: self.span_from(start), ..Block::default() });
        }
        if self.current().kind == TokenKind::Word {
            if let Some(statement) = self.parse_keyword_statement(start) {
                return statement;
            }
        }
        if let Some(declaration) = self.try_declaration(start) {
            return declaration;
        }
        let expression = self.parse_expression();
        self.expect_symbol(";");
        Statement::Expression(expression)
    }

    fn parse_keyword_statement(&mut self, start: usize) -> Option<Statement> {
        let word = self.current_text();
        Some(match word {
            "unchecked" if self.is_symbol_at(1, "{") => Statement::Block(self.parse_block()),
            "if" => self.parse_if(start),
            "for" => self.parse_for(start),
            "while" => {
                self.advance();
                let condition = self.parse_condition();
                let body = Box::new(self.parse_statement());
                Statement::While { condition, body, span: self.span_from(start) }
            }
            "do" => {
                self.advance();
                let body = Box::new(self.parse_statement());
                self.eat_word("while");
                let condition = self.parse_condition();
                self.expect_symbol(";");
                Statement::DoWhile { body, condition, span: self.span_from(start) }
            }
            "return" => {
                self.advance();
                let value = if self.is_symbol(";") { None } else { Some(self.parse_expression()) };
                self.expect_symbol(";");
                Statement::Return { value, span: self.span_from(start) }
            }
            "emit" => {
                self.advance();
                let call = self.parse_expression();
                self.expect_symbol(";");
                Statement::Emit { call, span: self.span_from(start) }
            }
            "revert" if !self.is_symbol_at(1, "=") && !self.is_symbol_at(1, ".") => {
                self.advance();
                let call = if self.is_symbol(";") { None } else { Some(self.parse_expression()) };
                self.expect_symbol(";");
                Statement::Revert { call, span: self.span_from(start) }
            }
            "try" => self.parse_try(start),
            "assembly" => self.parse_assembly(start),
            "break" => {
                self.advance();
                self.expect_symbol(";");
                Statement::Break(self.span_from(start))
            }
            "continue" => {
                self.advance();
                self.expect_symbol(";");
                Statement::Continue(self.span_from(start))
            }
            _ => return None,
        })
    }

    fn parse_condition(&mut self) -> crate::ast::Expression {
        self.expect_symbol("(");
        let condition = self.parse_expression();
        self.expect_symbol(")");
        condition
    }

    fn parse_if(&mut self, start: usize) -> Statement {
        self.advance();
        let condition = self.parse_condition();
        let then = Box::new(self.parse_statement());
        let otherwise = if self.eat_word("else") { Some(Box::new(self.parse_statement())) } else { None };
        Statement::If { condition, then, otherwise, span: self.span_from(start) }
    }

    fn parse_for(&mut self, start: usize) -> Statement {
        self.advance();
        self.expect_symbol("(");
        let init = if self.is_symbol(";") {
            self.advance();
            None
        } else {
            Some(Box::new(self.parse_statement()))
        };
        let condition = if self.is_symbol(";") { None } else { Some(self.parse_expression()) };
        self.expect_symbol(";");
        let step = if self.is_symbol(")") { None } else { Some(self.parse_expression()) };
        self.expect_symbol(")");
        let body = Box::new(self.parse_statement());
        Statement::For { init, condition, step, body, span: self.span_from(start) }
    }

    fn parse_try(&mut self, start: usize) -> Statement {
        self.advance();
        let call = self.parse_expression();
        let returns = if self.eat_word("returns") { self.parse_parameters() } else { Vec::new() };
        let body = self.parse_block();
        let mut catches = Vec::new();
        while self.is_word("catch") {
            self.advance();
            let name = if self.is_any_word() { Some(self.take_name()) } else { None };
            let parameters = if self.is_symbol("(") { self.parse_parameters() } else { Vec::new() };
            let body = self.parse_block();
            catches.push(CatchClause { name, parameters, body });
        }
        Statement::Try { call, returns, body, catches, span: self.span_from(start) }
    }

    fn parse_assembly(&mut self, start: usize) -> Statement {
        self.advance();
        if self.current().kind == TokenKind::Text {
            self.advance();
        }
        if self.is_symbol("(") {
            self.skip_balanced("(", ")");
        }
        if self.is_symbol("{") {
            self.skip_balanced("{", "}");
        } else {
            self.error_here("expected '{'");
        }
        Statement::Assembly { span: self.span_from(start) }
    }

    fn try_declaration(&mut self, start: usize) -> Option<Statement> {
        let mark = self.mark();
        let variables = if self.is_symbol("(") {
            self.try_tuple_declaration()
        } else {
            self.try_single_declaration().map(|parameter| vec![Some(parameter)])
        };
        let Some(variables) = variables else {
            self.reset(mark);
            return None;
        };
        let value = if self.eat_symbol("=") { Some(self.parse_expression()) } else { None };
        self.expect_symbol(";");
        Some(Statement::Declaration { variables, value, span: self.span_from(start) })
    }

    fn try_single_declaration(&mut self) -> Option<Parameter> {
        if self.current().kind != TokenKind::Word || self.is_word("delete") {
            return None;
        }
        let parameter = self.parse_declared_variable()?;
        if self.is_symbol("=") || self.is_symbol(";") {
            return Some(parameter);
        }
        None
    }

    fn parse_declared_variable(&mut self) -> Option<Parameter> {
        let start = self.current().span.start as usize;
        let errors_before = self.errors.len();
        let type_name = self.parse_type_name();
        if self.errors.len() > errors_before {
            return None;
        }
        let mut location = None;
        if self.is_any_word() && LOCATIONS.contains(&self.current_text()) {
            location = Some(self.current_text().to_string());
            self.advance();
        }
        if !self.is_any_word() {
            return None;
        }
        let name = self.take_name();
        Some(Parameter {
            type_name,
            location,
            indexed: false,
            name: Some(name),
            span: self.span_from(start),
        })
    }

    fn try_tuple_declaration(&mut self) -> Option<Vec<Option<Parameter>>> {
        self.advance();
        let mut variables = Vec::new();
        loop {
            if self.is_symbol(",") {
                self.advance();
                variables.push(None);
                continue;
            }
            if self.is_symbol(")") {
                break;
            }
            variables.push(Some(self.parse_declared_variable()?));
            if !self.eat_symbol(",") {
                break;
            }
        }
        if !self.eat_symbol(")") || !self.is_symbol("=") {
            return None;
        }
        Some(variables)
    }

    pub fn empty_span(&self) -> Span {
        let at = self.current().span.start as usize;
        Span::new(at, at)
    }
}
