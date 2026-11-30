const LONG_SYMBOLS: [&str; 30] = [
    ">>>=", "<<=", ">>=", ">>>", "**", "=>", "->", "++", "--", "&&", "||", "==", "!=", "<=", ">=",
    "+=", "-=", "*=", "/=", "%=", "&=", "|=", "^=", "<<", ">>", ":=", "=:", "::", "..", "...",
];

pub fn symbol_length(rest: &str) -> usize {
    for symbol in LONG_SYMBOLS {
        if rest.starts_with(symbol) {
            return symbol.len();
        }
    }
    rest.chars().next().map(|character| character.len_utf8()).unwrap_or(1)
}
