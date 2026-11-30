pub fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'$'
}

pub fn word_start(text: &str, end: usize) -> usize {
    let bytes = text.as_bytes();
    let mut start = end.min(bytes.len());
    while start > 0 && is_word_byte(bytes[start - 1]) {
        start -= 1;
    }
    start
}

fn matching_open(bytes: &[u8], close_at: usize) -> Option<usize> {
    let close = bytes[close_at];
    let open = if close == b')' { b'(' } else { b'[' };
    let mut depth = 0usize;
    let mut index = close_at + 1;
    while index > 0 {
        index -= 1;
        if bytes[index] == close {
            depth += 1;
        } else if bytes[index] == open {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        } else if bytes[index] == b';' || bytes[index] == b'{' || bytes[index] == b'}' {
            return None;
        }
    }
    None
}

fn skip_space_back(bytes: &[u8], mut end: usize) -> usize {
    while end > 0 && bytes[end - 1].is_ascii_whitespace() {
        end -= 1;
    }
    end
}

pub fn chain_start(text: &str, end: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut index = skip_space_back(bytes, end.min(bytes.len()));
    let mut found = false;
    loop {
        let before = index;
        if index > 0 && (bytes[index - 1] == b')' || bytes[index - 1] == b']') {
            index = matching_open(bytes, index - 1)?;
            while index > 0 && is_word_byte(bytes[index - 1]) {
                index -= 1;
            }
            found = true;
        } else if index > 0 && is_word_byte(bytes[index - 1]) {
            index = word_start(text, index);
            found = true;
        } else {
            break;
        }
        let spaced = skip_space_back(bytes, index);
        if spaced > 0 && bytes[spaced - 1] == b'.' {
            index = skip_space_back(bytes, spaced - 1);
        } else if index > 0 && (bytes[index - 1] == b')' || bytes[index - 1] == b']') && before != index {
            continue;
        } else {
            break;
        }
    }
    if found {
        Some(index)
    } else {
        None
    }
}

pub fn line_start(text: &str, offset: usize) -> usize {
    text[..offset.min(text.len())].rfind('\n').map(|index| index + 1).unwrap_or(0)
}

pub fn statement_prefix(text: &str, offset: usize) -> &str {
    let before = &text[..offset.min(text.len())];
    let start = before.rfind([';', '{', '}']).map(|index| index + 1).unwrap_or(0);
    &before[start..]
}

pub fn previous_word(text: &str, end: usize) -> &str {
    let bytes = text.as_bytes();
    let spaced = skip_space_back(bytes, end.min(bytes.len()));
    let start = word_start(text, spaced);
    &text[start..spaced]
}
