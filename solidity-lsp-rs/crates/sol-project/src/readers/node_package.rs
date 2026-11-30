use std::path::Path;

pub fn dependency_version(root: &Path, package: &str) -> Option<String> {
    let installed = root.join("node_modules").join(package).join("package.json");
    if let Ok(text) = std::fs::read_to_string(installed) {
        if let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) {
            if let Some(version) = value.get("version").and_then(|item| item.as_str()) {
                return Some(version.to_string());
            }
        }
    }
    let text = std::fs::read_to_string(root.join("package.json")).ok()?;
    let value: serde_json::Value = serde_json::from_str(&text).ok()?;
    for section in ["devDependencies", "dependencies", "peerDependencies"] {
        if let Some(version) = value.get(section).and_then(|item| item.get(package)).and_then(|item| item.as_str()) {
            return Some(version.to_string());
        }
    }
    None
}

pub fn major_version(version: &str) -> Option<u32> {
    let digits: String = version
        .trim_start_matches(|character: char| !character.is_ascii_digit())
        .chars()
        .take_while(|character| character.is_ascii_digit())
        .collect();
    digits.parse().ok()
}
