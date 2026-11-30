use super::cursor::Parser;
use crate::ast::{Function, FunctionKind, ModifierCall};

const VISIBILITY: [&str; 4] = ["public", "external", "internal", "private"];
const MUTABILITY: [&str; 4] = ["pure", "view", "payable", "constant"];

impl<'a> Parser<'a> {
    pub fn parse_function(&mut self) -> Function {
        let start = self.current().span.start as usize;
        let doc = self.doc_before(start);
        let keyword = self.current_text();
        let mut kind = match keyword {
            "constructor" => FunctionKind::Constructor,
            "modifier" => FunctionKind::Modifier,
            "fallback" => FunctionKind::Fallback,
            "receive" => FunctionKind::Receive,
            _ => FunctionKind::Function,
        };
        self.advance();
        let name = match kind {
            FunctionKind::Function if self.is_symbol("(") => {
                kind = FunctionKind::Fallback;
                None
            }
            FunctionKind::Function | FunctionKind::Modifier => Some(self.expect_name()),
            _ => None,
        };
        let parameters = if self.is_symbol("(") { self.parse_parameters() } else { Vec::new() };
        let mut function = Function {
            kind,
            name,
            parameters,
            returns: Vec::new(),
            visibility: None,
            mutability: None,
            modifiers: Vec::new(),
            is_virtual: false,
            overrides: false,
            body: None,
            span: self.span_from(start),
            doc,
        };
        self.parse_function_attributes(&mut function);
        if self.is_symbol("{") {
            function.body = Some(self.parse_block());
        } else if !self.eat_symbol(";") {
            self.error_here("expected '{' or ';'");
        }
        function.span = self.span_from(start);
        function
    }

    fn parse_function_attributes(&mut self, function: &mut Function) {
        while self.is_any_word() {
            let word = self.current_text();
            if VISIBILITY.contains(&word) {
                function.visibility = Some(word.to_string());
                self.advance();
            } else if MUTABILITY.contains(&word) {
                function.mutability = Some(word.to_string());
                self.advance();
            } else if word == "virtual" {
                function.is_virtual = true;
                self.advance();
            } else if word == "override" {
                function.overrides = true;
                self.advance();
                if self.is_symbol("(") {
                    self.skip_balanced("(", ")");
                }
            } else if word == "returns" {
                self.advance();
                function.returns = self.parse_parameters();
            } else {
                function.modifiers.push(self.parse_modifier_call());
            }
        }
    }

    fn parse_modifier_call(&mut self) -> ModifierCall {
        let mut path = vec![self.take_name()];
        while self.is_symbol(".") && self.token_at(1).kind == crate::lexer::TokenKind::Word {
            self.advance();
            path.push(self.take_name());
        }
        let mut arguments = Vec::new();
        if self.eat_symbol("(") {
            while !self.is_symbol(")") && !self.at_end() {
                let before = self.position;
                arguments.push(self.parse_expression());
                if !self.eat_symbol(",") {
                    break;
                }
                if self.position == before {
                    self.advance();
                }
            }
            self.expect_symbol(")");
        }
        ModifierCall { path, arguments }
    }
}
