use super::cursor::Parser;
use super::type_name::is_basic_type;
use crate::ast::{Expression, NamedArgument, Name, TypeName};
use crate::lexer::TokenKind;
use crate::span::Span;

const ASSIGNMENT_OPERATORS: [&str; 11] =
    ["=", "+=", "-=", "*=", "/=", "%=", "|=", "&=", "^=", "<<=", ">>="];
const NUMBER_UNITS: [&str; 11] = [
    "wei", "gwei", "ether", "finney", "szabo", "seconds", "minutes", "hours", "days", "weeks", "years",
];

fn binary_power(operator: &str) -> Option<u8> {
    Some(match operator {
        "||" => 1,
        "&&" => 2,
        "==" | "!=" => 3,
        "<" | ">" | "<=" | ">=" => 4,
        "|" => 5,
        "^" => 6,
        "&" => 7,
        "<<" | ">>" | ">>>" => 8,
        "+" | "-" => 9,
        "*" | "/" | "%" => 10,
        "**" => 11,
        _ => return None,
    })
}

impl<'a> Parser<'a> {
    pub fn parse_expression(&mut self) -> Expression {
        let left = self.parse_conditional();
        if self.current().kind == TokenKind::Symbol {
            let operator = self.current_text();
            if ASSIGNMENT_OPERATORS.contains(&operator) || operator == ">>>=" {
                let operator = operator.to_string();
                self.advance();
                let right = self.parse_expression();
                let span = left.span().join(right.span());
                return Expression::Assign { left: Box::new(left), operator, right: Box::new(right), span };
            }
        }
        left
    }

    fn parse_conditional(&mut self) -> Expression {
        let condition = self.parse_binary(1);
        if !self.is_symbol("?") {
            return condition;
        }
        self.advance();
        let then = self.parse_expression();
        self.expect_symbol(":");
        let otherwise = self.parse_expression();
        let span = condition.span().join(otherwise.span());
        Expression::Conditional {
            condition: Box::new(condition),
            then: Box::new(then),
            otherwise: Box::new(otherwise),
            span,
        }
    }

    fn parse_binary(&mut self, minimum: u8) -> Expression {
        let mut left = self.parse_unary();
        loop {
            if self.current().kind != TokenKind::Symbol {
                break;
            }
            let operator = self.current_text();
            let Some(power) = binary_power(operator) else { break };
            if power < minimum {
                break;
            }
            let operator = operator.to_string();
            self.advance();
            let next_minimum = if operator == "**" { power } else { power + 1 };
            let right = self.parse_binary(next_minimum);
            let span = left.span().join(right.span());
            left = Expression::Binary { left: Box::new(left), operator, right: Box::new(right), span };
        }
        left
    }

    fn parse_unary(&mut self) -> Expression {
        let token = self.current();
        let text = self.current_text();
        let is_prefix = match token.kind {
            TokenKind::Symbol => matches!(text, "!" | "~" | "-" | "+" | "++" | "--"),
            TokenKind::Word => text == "delete",
            _ => false,
        };
        if is_prefix {
            self.advance();
            let operand = self.parse_unary();
            let span = token.span.join(operand.span());
            return Expression::Unary { operator: text.to_string(), operand: Box::new(operand), span };
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Expression {
        let mut expression = self.parse_primary();
        loop {
            if self.is_symbol(".") {
                self.advance();
                let member = if self.is_any_word() {
                    self.take_name()
                } else {
                    let at = self.current().span.start as usize;
                    Name { text: String::new(), span: Span::new(at, at) }
                };
                let span = expression.span().join(member.span);
                expression = Expression::Member { object: Box::new(expression), member, span };
            } else if self.is_symbol("(") {
                expression = self.parse_call(expression, Vec::new());
            } else if self.is_symbol("{") && self.looks_like_call_options() {
                let options = self.parse_named_arguments();
                if self.is_symbol("(") {
                    expression = self.parse_call(expression, options);
                }
            } else if self.is_symbol("[") {
                expression = self.parse_index(expression);
            } else if self.is_symbol("++") || self.is_symbol("--") {
                let operator = self.current_text().to_string();
                let token = self.advance();
                let span = expression.span().join(token.span);
                expression = Expression::Unary { operator, operand: Box::new(expression), span };
            } else {
                break;
            }
        }
        expression
    }

    fn looks_like_call_options(&self) -> bool {
        self.token_at(1).kind == TokenKind::Word && self.is_symbol_at(2, ":")
    }

    fn parse_named_arguments(&mut self) -> Vec<NamedArgument> {
        let mut result = Vec::new();
        self.expect_symbol("{");
        while !self.is_symbol("}") && !self.at_end() {
            let name = self.expect_name();
            self.expect_symbol(":");
            let value = self.parse_expression();
            result.push(NamedArgument { name, value });
            if !self.eat_symbol(",") {
                break;
            }
        }
        self.expect_symbol("}");
        result
    }

    fn parse_call(&mut self, callee: Expression, options: Vec<NamedArgument>) -> Expression {
        self.expect_symbol("(");
        let mut arguments = Vec::new();
        let mut named = Vec::new();
        if self.is_symbol("{") {
            named = self.parse_named_arguments();
        } else {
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
        }
        self.expect_symbol(")");
        let span = Span::new(callee.span().start as usize, self.previous_end());
        Expression::Call { callee: Box::new(callee), arguments, named, options, span }
    }

    fn parse_index(&mut self, object: Expression) -> Expression {
        self.advance();
        let mut index = None;
        let mut end = None;
        if !self.is_symbol("]") && !self.is_symbol(":") {
            index = Some(Box::new(self.parse_expression()));
        }
        if self.eat_symbol(":") && !self.is_symbol("]") {
            end = Some(Box::new(self.parse_expression()));
        }
        self.expect_symbol("]");
        let span = Span::new(object.span().start as usize, self.previous_end());
        Expression::Index { object: Box::new(object), index, end, span }
    }

    fn parse_primary(&mut self) -> Expression {
        let token = self.current();
        match token.kind {
            TokenKind::Number => {
                self.advance();
                if self.is_any_word() && NUMBER_UNITS.contains(&self.current_text()) {
                    self.advance();
                }
                Expression::Number(self.span_from(token.span.start as usize))
            }
            TokenKind::Text => {
                self.advance();
                while self.current().kind == TokenKind::Text {
                    self.advance();
                }
                Expression::Text(self.span_from(token.span.start as usize))
            }
            TokenKind::Word => self.parse_word_expression(),
            TokenKind::Symbol if self.is_symbol("(") => self.parse_tuple("(", ")"),
            TokenKind::Symbol if self.is_symbol("[") => self.parse_tuple("[", "]"),
            _ => {
                self.error_here("expected an expression");
                let at = token.span.start as usize;
                Expression::Missing(Span::new(at, at))
            }
        }
    }

    fn parse_word_expression(&mut self) -> Expression {
        let word = self.current_text();
        let token = self.current();
        match word {
            "true" | "false" => {
                self.advance();
                Expression::Bool(token.span)
            }
            "new" => {
                self.advance();
                let type_name = self.parse_type_name();
                Expression::New { type_name, span: self.span_from(token.span.start as usize) }
            }
            _ if is_basic_type(word) => {
                let name = self.take_name();
                if name.text == "address" && self.is_word("payable") {
                    self.advance();
                }
                let span = self.span_from(token.span.start as usize);
                Expression::Type { type_name: TypeName::Basic(name), span }
            }
            _ => Expression::Name(self.take_name()),
        }
    }

    fn parse_tuple(&mut self, open: &str, close: &str) -> Expression {
        let start = self.current().span.start as usize;
        self.expect_symbol(open);
        let mut items = Vec::new();
        let mut has_comma = false;
        while !self.is_symbol(close) && !self.at_end() {
            if self.is_symbol(",") {
                self.advance();
                items.push(None);
                has_comma = true;
                continue;
            }
            let before = self.position;
            items.push(Some(self.parse_expression()));
            if self.eat_symbol(",") {
                has_comma = true;
                if self.is_symbol(close) {
                    items.push(None);
                }
            } else {
                break;
            }
            if self.position == before {
                self.advance();
            }
        }
        self.expect_symbol(close);
        if open == "(" && items.len() == 1 && !has_comma {
            if let Some(Some(single)) = items.pop() {
                return single;
            }
        }
        Expression::Tuple { items, span: self.span_from(start) }
    }
}
