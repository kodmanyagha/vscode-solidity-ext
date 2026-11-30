use sol_syntax::Span;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    High,
    Medium,
    Low,
    Info,
    Gas,
}

impl Level {
    pub fn name(self) -> &'static str {
        match self {
            Level::High => "high",
            Level::Medium => "medium",
            Level::Low => "low",
            Level::Info => "info",
            Level::Gas => "gas",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Finding {
    pub span: Span,
    pub level: Level,
    pub id: &'static str,
    pub title: String,
    pub advice: String,
}

impl Finding {
    pub fn new(span: Span, level: Level, id: &'static str, title: &str, advice: &str) -> Finding {
        Finding { span, level, id, title: title.to_string(), advice: advice.to_string() }
    }
}
