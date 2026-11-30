use crate::settings::CompilerSettings;
use regex::Regex;
use std::sync::LazyLock;

static BLOCK_COMMENT: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?s)/\*.*?\*/").ok());
static LINE_COMMENT: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r"(?m)(^|\s)//[^\n]*").ok());
static QUOTED: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r#"["'`]([^"'`]+)["'`]"#).ok());
static VERSION: LazyLock<Option<Regex>> = LazyLock::new(|| Regex::new(r#"\bversion\s*:\s*["'`]([^"'`]+)["'`]"#).ok());

pub fn without_comments(text: &str) -> String {
    let (Some(block), Some(line)) = (BLOCK_COMMENT.as_ref(), LINE_COMMENT.as_ref()) else {
        return text.to_string();
    };
    let text = block.replace_all(text, " ");
    line.replace_all(&text, "$1").to_string()
}

pub fn find_block<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let pattern = Regex::new(&format!(r#"\b{}\s*:\s*([\{{\[])"#, regex::escape(key))).ok()?;
    let found = pattern.captures(text)?;
    let open_match = found.get(1)?;
    let (open, close) = if open_match.as_str() == "{" { (b'{', b'}') } else { (b'[', b']') };
    let bytes = text.as_bytes();
    let mut depth = 0usize;
    for index in open_match.start()..bytes.len() {
        if bytes[index] == open {
            depth += 1;
        } else if bytes[index] == close {
            depth -= 1;
            if depth == 0 {
                return Some(&text[open_match.start() + 1..index]);
            }
        }
    }
    Some(&text[open_match.start() + 1..])
}

pub fn quoted_strings(text: &str) -> Vec<String> {
    let Some(pattern) = QUOTED.as_ref() else { return Vec::new() };
    pattern.captures_iter(text).map(|found| found[1].to_string()).collect()
}

pub fn read_string(text: &str, key: &str) -> Option<String> {
    let pattern = Regex::new(&format!(r#"\b{}\s*:\s*["'`]([^"'`]+)["'`]"#, regex::escape(key))).ok()?;
    pattern.captures(text).map(|found| found[1].to_string())
}

pub fn read_flag(text: &str, key: &str) -> Option<bool> {
    let pattern = Regex::new(&format!(r"\b{}\s*:\s*(true|false)\b", regex::escape(key))).ok()?;
    pattern.captures(text).map(|found| &found[1] == "true")
}

pub fn read_number(text: &str, key: &str) -> Option<u32> {
    let pattern = Regex::new(&format!(r"\b{}\s*:\s*([0-9_]+)", regex::escape(key))).ok()?;
    let found = pattern.captures(text)?;
    found[1].replace('_', "").parse().ok()
}

pub fn read_compiler_settings(text: &str) -> CompilerSettings {
    let mut settings = CompilerSettings::default();
    let mut versions = Vec::new();
    if let Some(single) = read_string(text, "solidity") {
        versions.push(single);
    }
    if let Some(version_pattern) = VERSION.as_ref() {
        for found in version_pattern.captures_iter(text) {
            let version = found[1].to_string();
            if !versions.contains(&version) {
                versions.push(version);
            }
        }
    }
    settings.versions = versions;
    if let Some(optimizer) = find_block(text, "optimizer") {
        settings.optimizer_enabled = read_flag(optimizer, "enabled");
        settings.optimizer_runs = read_number(optimizer, "runs");
    }
    settings.via_ir = read_flag(text, "viaIR");
    settings.evm_version = read_string(text, "evmVersion");
    settings
}
