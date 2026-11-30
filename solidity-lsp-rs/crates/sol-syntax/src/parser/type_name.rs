use super::cursor::Parser;
use crate::ast::{Name, TypeName};
use crate::lexer::TokenKind;
use crate::span::Span;

pub fn is_basic_type(word: &str) -> bool {
    if matches!(word, "bool" | "string" | "address" | "byte" | "var" | "bytes") {
        return true;
    }
    for prefix in ["uint", "int", "bytes", "ufixed", "fixed"] {
        if let Some(rest) = word.strip_prefix(prefix) {
            if !rest.is_empty() && rest.chars().all(|c| c.is_ascii_digit() || c == 'x') {
                return true;
            }
        }
    }
    false
}

impl<'a> Parser<'a> {
    pub fn parse_type_name(&mut self) -> TypeName {
        let start = self.current().span.start as usize;
        let mut type_name = self.parse_type_core();
        while self.is_symbol("[") {
            self.advance();
            let length = if self.is_symbol("]") { None } else { Some(Box::new(self.parse_expression())) };
            self.expect_symbol("]");
            type_name = TypeName::Array { base: Box::new(type_name), length, span: self.span_from(start) };
        }
        type_name
    }

    fn parse_type_core(&mut self) -> TypeName {
        let token = self.current();
        if token.kind != TokenKind::Word {
            self.error_here("expected a type");
            return TypeName::Missing(Span::new(token.span.start as usize, token.span.start as usize));
        }
        let word = self.current_text();
        if word == "mapping" {
            return self.parse_mapping();
        }
        if word == "function" {
            return self.parse_function_type();
        }
        if is_basic_type(word) && !self.is_symbol_at(1, ".") {
            let name = self.take_name();
            if name.text == "address" && self.is_word("payable") {
                self.advance();
            }
            return TypeName::Basic(name);
        }
        let mut parts = vec![self.take_name()];
        while self.is_symbol(".") && self.token_at(1).kind == TokenKind::Word {
            self.advance();
            parts.push(self.take_name());
        }
        TypeName::Path(parts)
    }

    fn parse_mapping(&mut self) -> TypeName {
        let start = self.current().span.start as usize;
        self.advance();
        self.expect_symbol("(");
        let key = self.parse_type_name();
        let key_name = self.optional_mapping_name();
        self.expect_symbol("=>");
        let value = self.parse_type_name();
        let value_name = self.optional_mapping_name();
        self.expect_symbol(")");
        TypeName::Mapping {
            key: Box::new(key),
            key_name,
            value: Box::new(value),
            value_name,
            span: self.span_from(start),
        }
    }

    fn optional_mapping_name(&mut self) -> Option<Name> {
        if self.is_any_word() {
            return Some(self.take_name());
        }
        None
    }

    fn parse_function_type(&mut self) -> TypeName {
        let start = self.current().span.start as usize;
        self.advance();
        self.parse_parameters();
        loop {
            if self.is_word("returns") {
                self.advance();
                self.parse_parameters();
                continue;
            }
            let is_attribute = matches!(
                self.current_text(),
                "internal" | "external" | "pure" | "view" | "payable" | "public" | "private"
            );
            if self.is_any_word() && is_attribute {
                self.advance();
                continue;
            }
            break;
        }
        TypeName::Function { span: self.span_from(start) }
    }
}
