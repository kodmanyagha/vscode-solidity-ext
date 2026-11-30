#[derive(Debug, Default, Clone, Copy)]
pub struct LineFacts {
    pub opens: i32,
    pub closes: i32,
    pub starts_with_closer: i32,
    pub last_code_char: Option<char>,
    pub is_comment_only: bool,
    pub ends_inside_block_comment: bool,
}

pub fn scan_line(line: &str, in_block_comment: bool) -> LineFacts {
    let mut facts = LineFacts::default();
    let mut in_block = in_block_comment;
    let mut quote: Option<char> = None;
    let mut escaped = false;
    let mut seen_code = false;
    let mut leading = true;
    let characters: Vec<char> = line.chars().collect();
    let mut index = 0;
    while index < characters.len() {
        let character = characters[index];
        let next = characters.get(index + 1).copied();
        if in_block {
            if character == '*' && next == Some('/') {
                in_block = false;
                index += 2;
                continue;
            }
            index += 1;
            continue;
        }
        if let Some(open_quote) = quote {
            if escaped {
                escaped = false;
            } else if character == '\\' {
                escaped = true;
            } else if character == open_quote {
                quote = None;
            }
            facts.last_code_char = Some(character);
            index += 1;
            continue;
        }
        if character == '/' && next == Some('/') {
            break;
        }
        if character == '/' && next == Some('*') {
            in_block = true;
            index += 2;
            continue;
        }
        if character.is_whitespace() {
            index += 1;
            continue;
        }
        seen_code = true;
        match character {
            '"' | '\'' => {
                quote = Some(character);
                leading = false;
            }
            '{' | '(' | '[' => {
                facts.opens += 1;
                leading = false;
            }
            '}' | ')' | ']' => {
                facts.closes += 1;
                if leading {
                    facts.starts_with_closer += 1;
                }
            }
            _ => leading = false,
        }
        facts.last_code_char = Some(character);
        index += 1;
    }
    facts.is_comment_only = !seen_code;
    facts.ends_inside_block_comment = in_block;
    facts
}
