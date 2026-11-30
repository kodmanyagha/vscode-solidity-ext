use crate::ast::Name;
use crate::lexer::{Comment, Token, TokenKind};
use crate::span::Span;

#[derive(Debug, Clone, PartialEq)]
pub struct SyntaxError {
    pub message: String,
    pub span: Span,
}

pub struct Mark {
    position: usize,
    error_count: usize,
}

pub struct Parser<'a> {
    pub source: &'a str,
    pub tokens: Vec<Token>,
    pub comments: Vec<Comment>,
    pub position: usize,
    pub errors: Vec<SyntaxError>,
}

impl<'a> Parser<'a> {
    pub fn text(&self, span: Span) -> &'a str {
        span.text(self.source)
    }

    pub fn current(&self) -> Token {
        self.tokens[self.position.min(self.tokens.len() - 1)]
    }

    pub fn token_at(&self, distance: usize) -> Token {
        self.tokens[(self.position + distance).min(self.tokens.len() - 1)]
    }

    pub fn current_text(&self) -> &'a str {
        self.text(self.current().span)
    }

    pub fn at_end(&self) -> bool {
        self.current().kind == TokenKind::End
    }

    pub fn advance(&mut self) -> Token {
        let token = self.current();
        if token.kind != TokenKind::End {
            self.position += 1;
        }
        token
    }

    pub fn is_symbol(&self, symbol: &str) -> bool {
        let token = self.current();
        token.kind == TokenKind::Symbol && self.text(token.span) == symbol
    }

    pub fn is_word(&self, word: &str) -> bool {
        let token = self.current();
        token.kind == TokenKind::Word && self.text(token.span) == word
    }

    pub fn is_symbol_at(&self, distance: usize, symbol: &str) -> bool {
        let token = self.token_at(distance);
        token.kind == TokenKind::Symbol && self.text(token.span) == symbol
    }

    pub fn is_word_at(&self, distance: usize, word: &str) -> bool {
        let token = self.token_at(distance);
        token.kind == TokenKind::Word && self.text(token.span) == word
    }

    pub fn is_any_word(&self) -> bool {
        self.current().kind == TokenKind::Word
    }

    pub fn eat_symbol(&mut self, symbol: &str) -> bool {
        if self.is_symbol(symbol) {
            self.advance();
            return true;
        }
        false
    }

    pub fn eat_word(&mut self, word: &str) -> bool {
        if self.is_word(word) {
            self.advance();
            return true;
        }
        false
    }

    pub fn expect_symbol(&mut self, symbol: &str) -> bool {
        if self.eat_symbol(symbol) {
            return true;
        }
        let message = format!("expected '{}'", symbol);
        self.error_here(&message);
        false
    }

    pub fn expect_name(&mut self) -> Name {
        if self.is_any_word() {
            let token = self.advance();
            return Name { text: self.text(token.span).to_string(), span: token.span };
        }
        self.error_here("expected a name");
        let at = self.current().span.start as usize;
        Name { text: String::new(), span: Span::new(at, at) }
    }

    pub fn take_name(&mut self) -> Name {
        let token = self.advance();
        Name { text: self.text(token.span).to_string(), span: token.span }
    }

    pub fn error_here(&mut self, message: &str) {
        let span = self.current().span;
        self.error_at(message, span);
    }

    pub fn error_at(&mut self, message: &str, span: Span) {
        if self.errors.last().is_some_and(|last| last.span.start == span.start) {
            return;
        }
        self.errors.push(SyntaxError { message: message.to_string(), span });
    }

    pub fn previous_end(&self) -> usize {
        if self.position == 0 {
            return 0;
        }
        self.tokens[self.position - 1].span.end as usize
    }

    pub fn span_from(&self, start: usize) -> Span {
        Span::new(start, self.previous_end().max(start))
    }

    pub fn mark(&self) -> Mark {
        Mark { position: self.position, error_count: self.errors.len() }
    }

    pub fn reset(&mut self, mark: Mark) {
        self.position = mark.position;
        self.errors.truncate(mark.error_count);
    }

    pub fn doc_before(&self, start: usize) -> Option<Span> {
        let upto = self.comments.partition_point(|comment| (comment.span.end as usize) <= start);
        let mut first: Option<Span> = None;
        let mut limit = start;
        for comment in self.comments[..upto].iter().rev() {
            let between = &self.source[comment.span.end as usize..limit];
            if !comment.is_doc || !between.trim().is_empty() {
                break;
            }
            first = Some(match first {
                Some(found) => found.join(comment.span),
                None => comment.span,
            });
            limit = comment.span.start as usize;
        }
        first
    }

    pub fn skip_balanced(&mut self, open: &str, close: &str) {
        let mut depth = 0usize;
        while !self.at_end() {
            if self.is_symbol(open) {
                depth += 1;
            } else if self.is_symbol(close) {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    self.advance();
                    return;
                }
            }
            self.advance();
        }
    }
}
