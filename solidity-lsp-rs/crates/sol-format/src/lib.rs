mod options;
mod scan_line;

pub use options::Options;
use scan_line::scan_line;

pub fn format_lines(text: &str, options: &Options) -> Vec<String> {
    let mut output: Vec<String> = Vec::new();
    let mut depth: i32 = 0;
    let mut in_block_comment = false;
    let mut previous_code_end: Option<char> = None;
    let mut previous_was_blank = true;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() {
            if options.collapse_blank_lines && previous_was_blank {
                continue;
            }
            previous_was_blank = true;
            output.push(String::new());
            continue;
        }
        previous_was_blank = false;
        let facts = scan_line(line, in_block_comment);
        if in_block_comment {
            let level = depth.max(0) as usize;
            let extra = if line.starts_with('*') { " " } else { "" };
            output.push(format!("{}{}{}", options.indent.repeat(level), extra, line));
            in_block_comment = facts.ends_inside_block_comment;
            continue;
        }
        let dedent = facts.starts_with_closer;
        let wants_continuation = !facts.is_comment_only
            && matches!(previous_code_end, Some(last) if !matches!(last, ';' | '{' | '}' | ',' | '(' | '[' | ':'))
            && !line.starts_with('{')
            && !line.starts_with('}')
            && depth >= 0;
        let level = (depth - dedent).max(0) as usize + usize::from(wants_continuation);
        output.push(format!("{}{}", options.indent.repeat(level), line));
        depth += facts.opens - facts.closes;
        if depth < 0 {
            depth = 0;
        }
        in_block_comment = facts.ends_inside_block_comment;
        if !facts.is_comment_only {
            previous_code_end = facts.last_code_char;
        }
    }
    while output.last().is_some_and(|line| line.is_empty()) {
        output.pop();
    }
    output
}

pub fn format_text(text: &str, options: &Options) -> String {
    let lines = format_lines(text, options);
    if lines.is_empty() {
        return String::new();
    }
    let mut result = lines.join("\n");
    result.push('\n');
    result
}
