pub fn clean_comment(raw: &str) -> String {
    let mut lines = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        let line = line
            .trim_start_matches("/**")
            .trim_start_matches("///")
            .trim_start_matches("//")
            .trim_end_matches("*/");
        let line = line.trim();
        let line = line.strip_prefix('*').unwrap_or(line);
        lines.push(line.trim().to_string());
    }
    lines.join("\n").trim().to_string()
}

pub fn doc_to_markdown(raw: &str) -> String {
    let cleaned = clean_comment(raw);
    let mut sections: Vec<(String, String)> = Vec::new();
    let mut current_tag = "notice".to_string();
    let mut current_text = String::new();
    for line in cleaned.lines() {
        if let Some(rest) = line.strip_prefix('@') {
            if !current_text.trim().is_empty() {
                sections.push((current_tag.clone(), current_text.trim().to_string()));
            }
            let (tag, text) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
            current_tag = tag.to_string();
            current_text = text.to_string();
        } else {
            current_text.push('\n');
            current_text.push_str(line);
        }
    }
    if !current_text.trim().is_empty() {
        sections.push((current_tag, current_text.trim().to_string()));
    }
    let mut output = Vec::new();
    for (tag, text) in sections {
        match tag.as_str() {
            "notice" | "title" => output.push(text),
            "dev" => output.push(format!("*{}*", text.replace('\n', " "))),
            "param" => {
                let (name, rest) = text.split_once(char::is_whitespace).unwrap_or((&text, ""));
                output.push(format!("- `{}` {}", name, rest.trim()));
            }
            "return" => output.push(format!("- returns: {}", text)),
            "author" => output.push(format!("Author: {}", text)),
            other => output.push(format!("{}: {}", other, text)),
        }
    }
    output.join("\n\n")
}
