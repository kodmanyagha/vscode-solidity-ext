use super::symbols::symbol_length;
use super::token::{Comment, Lexed, Token, TokenKind};
use crate::span::Span;

fn is_word_start(byte: u8) -> bool {
    byte.is_ascii_alphabetic() || byte == b'_' || byte == b'$' || byte >= 0x80
}

fn is_word_part(byte: u8) -> bool {
    is_word_start(byte) || byte.is_ascii_digit()
}

fn skip_line_comment(bytes: &[u8], mut index: usize) -> usize {
    while index < bytes.len() && bytes[index] != b'\n' {
        index += 1;
    }
    index
}

fn skip_block_comment(bytes: &[u8], start: usize) -> usize {
    let mut index = start + 2;
    while index + 1 < bytes.len() {
        if bytes[index] == b'*' && bytes[index + 1] == b'/' {
            return index + 2;
        }
        index += 1;
    }
    bytes.len()
}

fn scan_text(bytes: &[u8], start: usize) -> usize {
    let quote = bytes[start];
    let mut index = start + 1;
    while index < bytes.len() {
        match bytes[index] {
            b'\\' => index += 2,
            b'\n' => return index,
            byte if byte == quote => return index + 1,
            _ => index += 1,
        }
    }
    bytes.len()
}

fn scan_number(bytes: &[u8], start: usize) -> usize {
    let mut index = start;
    if bytes[index] == b'0' && index + 1 < bytes.len() && (bytes[index + 1] | 0x20) == b'x' {
        index += 2;
        while index < bytes.len() && (bytes[index].is_ascii_hexdigit() || bytes[index] == b'_') {
            index += 1;
        }
        return index;
    }
    while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'_') {
        index += 1;
    }
    if index + 1 < bytes.len() && bytes[index] == b'.' && bytes[index + 1].is_ascii_digit() {
        index += 1;
        while index < bytes.len() && (bytes[index].is_ascii_digit() || bytes[index] == b'_') {
            index += 1;
        }
    }
    if index < bytes.len() && (bytes[index] | 0x20) == b'e' {
        let mut after = index + 1;
        if after < bytes.len() && (bytes[after] == b'-' || bytes[after] == b'+') {
            after += 1;
        }
        if after < bytes.len() && bytes[after].is_ascii_digit() {
            index = after;
            while index < bytes.len() && bytes[index].is_ascii_digit() {
                index += 1;
            }
        }
    }
    index
}

pub fn lex(source: &str) -> Lexed {
    let bytes = source.as_bytes();
    let mut tokens = Vec::new();
    let mut comments = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let byte = bytes[index];
        if byte.is_ascii_whitespace() {
            index += 1;
            continue;
        }
        if byte == b'/' && bytes.get(index + 1) == Some(&b'/') {
            let end = skip_line_comment(bytes, index);
            let is_doc = bytes.get(index + 2) == Some(&b'/') && bytes.get(index + 3) != Some(&b'/');
            comments.push(Comment { span: Span::new(index, end), is_doc });
            index = end;
            continue;
        }
        if byte == b'/' && bytes.get(index + 1) == Some(&b'*') {
            let end = skip_block_comment(bytes, index);
            let is_doc = bytes.get(index + 2) == Some(&b'*') && bytes.get(index + 3) != Some(&b'/');
            comments.push(Comment { span: Span::new(index, end), is_doc });
            index = end;
            continue;
        }
        if byte == b'"' || byte == b'\'' {
            let end = scan_text(bytes, index);
            tokens.push(Token { kind: TokenKind::Text, span: Span::new(index, end) });
            index = end;
            continue;
        }
        if byte.is_ascii_digit() || (byte == b'.' && bytes.get(index + 1).is_some_and(u8::is_ascii_digit)) {
            let end = scan_number(bytes, index).max(index + 1);
            tokens.push(Token { kind: TokenKind::Number, span: Span::new(index, end) });
            index = end;
            continue;
        }
        if is_word_start(byte) {
            let mut end = index;
            while end < bytes.len() && is_word_part(bytes[end]) {
                end += 1;
            }
            let word = &source[index..end];
            let quote_follows = matches!(bytes.get(end), Some(b'"') | Some(b'\''));
            if quote_follows && (word == "hex" || word == "unicode") {
                let text_end = scan_text(bytes, end);
                tokens.push(Token { kind: TokenKind::Text, span: Span::new(index, text_end) });
                index = text_end;
                continue;
            }
            tokens.push(Token { kind: TokenKind::Word, span: Span::new(index, end) });
            index = end;
            continue;
        }
        let length = symbol_length(&source[index..]);
        tokens.push(Token { kind: TokenKind::Symbol, span: Span::new(index, index + length) });
        index += length;
    }
    tokens.push(Token { kind: TokenKind::End, span: Span::new(bytes.len(), bytes.len()) });
    Lexed { tokens, comments }
}
