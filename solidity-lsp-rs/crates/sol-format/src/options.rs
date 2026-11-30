#[derive(Debug, Clone)]
pub struct Options {
    pub indent: String,
    pub collapse_blank_lines: bool,
}

impl Options {
    pub fn spaces(count: usize) -> Options {
        Options { indent: " ".repeat(count), collapse_blank_lines: true }
    }

    pub fn tab() -> Options {
        Options { indent: "\t".to_string(), collapse_blank_lines: true }
    }
}

impl Default for Options {
    fn default() -> Options {
        Options::spaces(4)
    }
}
