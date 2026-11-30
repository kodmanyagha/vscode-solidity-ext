mod contract;
mod cursor;
mod declaration;
mod expression;
mod function;
mod parameter;
mod statement;
mod type_name;

pub use cursor::{Parser, SyntaxError};
pub use type_name::is_basic_type;

use crate::ast::Item;
use crate::lexer::{lex, Comment};

pub struct SourceFile {
    pub items: Vec<Item>,
    pub errors: Vec<SyntaxError>,
    pub comments: Vec<Comment>,
}

pub fn parse(source: &str) -> SourceFile {
    let lexed = lex(source);
    let mut parser = Parser {
        source,
        tokens: lexed.tokens,
        comments: lexed.comments,
        position: 0,
        errors: Vec::new(),
    };
    let mut items = Vec::new();
    while !parser.at_end() {
        let before = parser.position;
        match parser.parse_member_or_item() {
            Some(item) => items.push(item),
            None => {
                parser.error_here("unexpected token");
                parser.advance();
            }
        }
        if parser.position == before {
            parser.advance();
        }
    }
    SourceFile { items, errors: parser.errors, comments: parser.comments }
}

pub fn parse_expression_text(source: &str) -> Option<crate::ast::Expression> {
    let lexed = lex(source);
    let mut parser = Parser {
        source,
        tokens: lexed.tokens,
        comments: lexed.comments,
        position: 0,
        errors: Vec::new(),
    };
    let expression = parser.parse_expression();
    if parser.errors.is_empty() && parser.at_end() {
        return Some(expression);
    }
    None
}
