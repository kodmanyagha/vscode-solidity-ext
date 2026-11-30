use crate::framework::Framework;
use crate::project::Project;

pub fn package_name_of(import_path: &str) -> Option<String> {
    if import_path.starts_with('.') || import_path.starts_with('/') || import_path.contains("://") {
        return None;
    }
    let mut parts = import_path.split('/');
    let first = parts.next()?;
    if first.is_empty() {
        return None;
    }
    if first.starts_with('@') {
        let second = parts.next()?;
        return Some(format!("{}/{}", first, second));
    }
    Some(first.to_string())
}

pub fn install_hint(project: &Project, import_path: &str) -> Option<String> {
    let package = package_name_of(import_path)?;
    let hint = if project.has(Framework::Foundry) && !project.has(Framework::HardhatTwo) && !project.has(Framework::HardhatThree) {
        format!("forge install <github user>/{}", package.trim_start_matches('@').replace('/', "-"))
    } else if project.has(Framework::Ape) {
        format!("ape pm install <github user>/{}", package.trim_start_matches('@'))
    } else if project.has(Framework::Brownie) {
        format!("brownie pm install <github user>/{}", package.trim_start_matches('@'))
    } else {
        format!("npm install {}", package)
    };
    Some(hint)
}
