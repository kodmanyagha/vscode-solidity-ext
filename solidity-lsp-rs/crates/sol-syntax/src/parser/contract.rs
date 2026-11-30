use super::cursor::Parser;
use crate::ast::{BaseContract, Contract, ContractKind, Import, ImportKind, ImportName, Pragma};
use crate::lexer::TokenKind;
use crate::span::Span;

impl<'a> Parser<'a> {
    pub fn parse_pragma(&mut self) -> Pragma {
        let start = self.current().span.start as usize;
        self.advance();
        let name = if self.is_any_word() { self.take_name().text } else { String::new() };
        let value_start = self.current().span.start as usize;
        while !self.is_symbol(";") && !self.at_end() {
            self.advance();
        }
        let value_end = self.current().span.start as usize;
        self.expect_symbol(";");
        let value = self.source.get(value_start..value_end).unwrap_or("").trim().to_string();
        Pragma { name, value, span: self.span_from(start) }
    }

    pub fn parse_import(&mut self) -> Import {
        let start = self.current().span.start as usize;
        self.advance();
        let mut kind = ImportKind::Whole(None);
        let mut path = String::new();
        let mut path_span = Span::default();
        if self.is_symbol("*") {
            self.advance();
            self.eat_word("as");
            let alias = self.expect_name();
            self.eat_word("from");
            kind = ImportKind::Whole(Some(alias));
        } else if self.is_symbol("{") {
            self.advance();
            let mut names = Vec::new();
            while self.is_any_word() {
                let name = self.take_name();
                let alias = if self.eat_word("as") { Some(self.expect_name()) } else { None };
                names.push(ImportName { name, alias });
                if !self.eat_symbol(",") {
                    break;
                }
            }
            self.expect_symbol("}");
            self.eat_word("from");
            kind = ImportKind::Names(names);
        }
        if self.current().kind == TokenKind::Text {
            let token = self.advance();
            path_span = Span::new(token.span.start as usize + 1, (token.span.end as usize).saturating_sub(1));
            path = self.text(path_span).to_string();
        } else {
            self.error_here("expected an import path");
        }
        if matches!(kind, ImportKind::Whole(None)) && self.eat_word("as") {
            kind = ImportKind::Whole(Some(self.expect_name()));
        }
        self.expect_symbol(";");
        Import { path, path_span, kind, span: self.span_from(start) }
    }

    pub fn parse_contract(&mut self) -> Contract {
        let start = self.current().span.start as usize;
        let doc = self.doc_before(start);
        let is_abstract = self.eat_word("abstract");
        let kind = match self.current_text() {
            "interface" => ContractKind::Interface,
            "library" => ContractKind::Library,
            _ => ContractKind::Contract,
        };
        self.advance();
        let name = self.expect_name();
        if self.is_word("layout") {
            self.advance();
            self.eat_word("at");
            self.parse_expression();
        }
        let mut bases = Vec::new();
        if self.eat_word("is") {
            while self.is_any_word() {
                let path = self.parse_name_path();
                let mut arguments = Vec::new();
                if self.eat_symbol("(") {
                    while !self.is_symbol(")") && !self.at_end() {
                        arguments.push(self.parse_expression());
                        if !self.eat_symbol(",") {
                            break;
                        }
                    }
                    self.expect_symbol(")");
                }
                bases.push(BaseContract { path, arguments });
                if !self.eat_symbol(",") {
                    break;
                }
            }
        }
        let body_start = self.current().span.start as usize;
        let mut members = Vec::new();
        if self.expect_symbol("{") {
            self.parse_members(&mut members);
            self.expect_symbol("}");
        }
        Contract {
            kind,
            is_abstract,
            name,
            bases,
            members,
            body_span: self.span_from(body_start),
            span: self.span_from(start),
            doc,
        }
    }

    fn parse_members(&mut self, members: &mut Vec<crate::ast::Item>) {
        while !self.is_symbol("}") && !self.at_end() {
            let before = self.position;
            match self.parse_member_or_item() {
                Some(item) => members.push(item),
                None => {
                    self.error_here("unexpected token in contract");
                    self.advance();
                }
            }
            if self.position == before {
                self.advance();
            }
        }
    }
}
