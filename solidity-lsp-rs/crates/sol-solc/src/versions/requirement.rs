use super::version::Version;

#[derive(Debug, Clone, PartialEq)]
enum Operator {
    Equal,
    Greater,
    GreaterEqual,
    Less,
    LessEqual,
}

#[derive(Debug, Clone, PartialEq)]
struct Comparison {
    operator: Operator,
    version: Version,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Requirement {
    alternatives: Vec<Vec<Comparison>>,
}

fn partial_version(text: &str) -> Option<(Version, usize)> {
    let mut numbers = Vec::new();
    for part in text.split('.') {
        if part == "x" || part == "X" || part == "*" {
            break;
        }
        numbers.push(part.parse::<u32>().ok()?);
    }
    if numbers.is_empty() {
        return None;
    }
    let count = numbers.len();
    while numbers.len() < 3 {
        numbers.push(0);
    }
    Some((Version::new(numbers[0], numbers[1], numbers[2]), count))
}

fn comparisons_for(token: &str) -> Option<Vec<Comparison>> {
    let (operator_text, rest) = if let Some(rest) = token.strip_prefix(">=") {
        (">=", rest)
    } else if let Some(rest) = token.strip_prefix("<=") {
        ("<=", rest)
    } else if let Some(rest) = token.strip_prefix('>') {
        (">", rest)
    } else if let Some(rest) = token.strip_prefix('<') {
        ("<", rest)
    } else if let Some(rest) = token.strip_prefix('^') {
        ("^", rest)
    } else if let Some(rest) = token.strip_prefix('~') {
        ("~", rest)
    } else if let Some(rest) = token.strip_prefix('=') {
        ("=", rest)
    } else {
        ("=", token)
    };
    let (version, count) = partial_version(rest)?;
    let make = |operator, version| Comparison { operator, version };
    Some(match operator_text {
        ">=" => vec![make(Operator::GreaterEqual, version)],
        "<=" => {
            if count < 3 {
                vec![make(Operator::Less, bump_last(version, count))]
            } else {
                vec![make(Operator::LessEqual, version)]
            }
        }
        ">" => {
            if count < 3 {
                vec![make(Operator::GreaterEqual, bump_last(version, count))]
            } else {
                vec![make(Operator::Greater, version)]
            }
        }
        "<" => vec![make(Operator::Less, version)],
        "^" => {
            let upper = if version.major > 0 { Version::new(version.major + 1, 0, 0) } else { Version::new(0, version.minor + 1, 0) };
            vec![make(Operator::GreaterEqual, version), make(Operator::Less, upper)]
        }
        "~" => vec![make(Operator::GreaterEqual, version), make(Operator::Less, Version::new(version.major, version.minor + 1, 0))],
        _ => {
            if count == 3 {
                vec![make(Operator::Equal, version)]
            } else {
                vec![make(Operator::GreaterEqual, version), make(Operator::Less, bump_last(version, count))]
            }
        }
    })
}

fn bump_last(version: Version, count: usize) -> Version {
    match count {
        1 => Version::new(version.major + 1, 0, 0),
        2 => Version::new(version.major, version.minor + 1, 0),
        _ => Version::new(version.major, version.minor, version.patch + 1),
    }
}

impl Requirement {
    pub fn parse(text: &str) -> Option<Requirement> {
        let mut alternatives = Vec::new();
        for group in text.split("||") {
            let normalized = group.replace(">= ", ">=").replace("<= ", "<=").replace("^ ", "^").replace("~ ", "~").replace("> ", ">").replace("< ", "<").replace("= ", "=");
            let mut comparisons = Vec::new();
            for token in normalized.split_whitespace() {
                if token == "-" {
                    continue;
                }
                comparisons.extend(comparisons_for(token)?);
            }
            if comparisons.is_empty() {
                return None;
            }
            alternatives.push(comparisons);
        }
        if alternatives.is_empty() {
            return None;
        }
        Some(Requirement { alternatives })
    }

    pub fn matches(&self, version: &Version) -> bool {
        self.alternatives.iter().any(|group| {
            group.iter().all(|item| match item.operator {
                Operator::Equal => *version == item.version,
                Operator::Greater => *version > item.version,
                Operator::GreaterEqual => *version >= item.version,
                Operator::Less => *version < item.version,
                Operator::LessEqual => *version <= item.version,
            })
        })
    }
}
