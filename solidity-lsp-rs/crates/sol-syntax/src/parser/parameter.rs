use super::cursor::Parser;
use crate::ast::Parameter;

const LOCATIONS: [&str; 4] = ["memory", "storage", "calldata", "transient"];

impl<'a> Parser<'a> {
    pub fn parse_parameters(&mut self) -> Vec<Parameter> {
        let mut parameters = Vec::new();
        if !self.expect_symbol("(") {
            return parameters;
        }
        while !self.is_symbol(")") && !self.at_end() {
            let before = self.position;
            parameters.push(self.parse_parameter());
            if !self.eat_symbol(",") {
                break;
            }
            if self.position == before {
                self.advance();
            }
        }
        self.expect_symbol(")");
        parameters
    }

    pub fn parse_parameter(&mut self) -> Parameter {
        let start = self.current().span.start as usize;
        let type_name = self.parse_type_name();
        let mut location = None;
        let mut indexed = false;
        loop {
            if self.is_word("indexed") {
                indexed = true;
                self.advance();
            } else if self.is_any_word() && LOCATIONS.contains(&self.current_text()) {
                location = Some(self.current_text().to_string());
                self.advance();
            } else {
                break;
            }
        }
        let name = if self.is_any_word() { Some(self.take_name()) } else { None };
        Parameter { type_name, location, indexed, name, span: self.span_from(start) }
    }
}
