use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Remapping {
    pub context: String,
    pub prefix: String,
    pub target: String,
}

impl Remapping {
    pub fn parse(line: &str) -> Option<Remapping> {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            return None;
        }
        let (left, target) = line.split_once('=')?;
        let (context, prefix) = match left.split_once(':') {
            Some((context, prefix)) => (context.trim(), prefix.trim()),
            None => ("", left.trim()),
        };
        if prefix.is_empty() {
            return None;
        }
        Some(Remapping {
            context: context.to_string(),
            prefix: prefix.to_string(),
            target: target.trim().to_string(),
        })
    }

    pub fn to_text(&self) -> String {
        if self.context.is_empty() {
            return format!("{}={}", self.prefix, self.target);
        }
        format!("{}:{}={}", self.context, self.prefix, self.target)
    }

    pub fn applies_to(&self, importing_name: &str) -> bool {
        self.context.is_empty() || importing_name.starts_with(&self.context)
    }
}

pub fn read_remapping_file(path: &Path) -> Vec<Remapping> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    text.lines().filter_map(Remapping::parse).collect()
}

pub fn best_remapping<'a>(
    remappings: &'a [Remapping],
    importing_name: &str,
    import_path: &str,
) -> Option<&'a Remapping> {
    let mut best: Option<&Remapping> = None;
    for remapping in remappings {
        if !remapping.applies_to(importing_name) || !import_path.starts_with(&remapping.prefix) {
            continue;
        }
        let is_better = match best {
            None => true,
            Some(current) => {
                (remapping.context.len(), remapping.prefix.len())
                    > (current.context.len(), current.prefix.len())
            }
        };
        if is_better {
            best = Some(remapping);
        }
    }
    best
}
