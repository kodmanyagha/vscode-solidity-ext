mod scan;
mod symbols;
mod token;

pub use scan::lex;
pub use token::{Comment, Lexed, Token, TokenKind};
