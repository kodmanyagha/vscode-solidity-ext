use crate::project::Project;
use crate::remapping::{read_remapping_file, Remapping};
use std::path::{Path, PathBuf};

fn text_list(value: Option<&toml::Value>) -> Vec<String> {
    match value {
        Some(toml::Value::Array(items)) => {
            items.iter().filter_map(|item| item.as_str().map(str::to_string)).collect()
        }
        Some(toml::Value::String(single)) => vec![single.clone()],
        _ => Vec::new(),
    }
}

fn selected_profile(table: &toml::Value) -> toml::Value {
    let profile_name = std::env::var("FOUNDRY_PROFILE").unwrap_or_else(|_| "default".to_string());
    let profiles = table.get("profile");
    let mut merged = toml::map::Map::new();
    for name in ["default", profile_name.as_str()] {
        if let Some(profile) = profiles.and_then(|item| item.get(name)).and_then(|item| item.as_table()) {
            for (key, value) in profile {
                merged.insert(key.clone(), value.clone());
            }
        }
    }
    toml::Value::Table(merged)
}

pub fn read_foundry(project: &mut Project, config_path: &Path) {
    let root = project.root.clone();
    project.config_files.push(config_path.to_path_buf());
    let text = std::fs::read_to_string(config_path).unwrap_or_default();
    let parsed: toml::Value = match text.parse() {
        Ok(value) => value,
        Err(error) => {
            project.notes.push(format!("foundry.toml could not be read: {}", error));
            toml::Value::Table(Default::default())
        }
    };
    let profile = selected_profile(&parsed);
    let source = profile.get("src").and_then(|item| item.as_str()).unwrap_or("src");
    let test = profile.get("test").and_then(|item| item.as_str()).unwrap_or("test");
    let script = profile.get("script").and_then(|item| item.as_str()).unwrap_or("script");
    for folder in [source, test, script] {
        project.add_source_folder(root.join(folder));
    }
    let mut libraries = text_list(profile.get("libs"));
    if libraries.is_empty() {
        libraries.push("lib".to_string());
    }
    for library in &libraries {
        project.add_library_folder(root.join(library));
    }
    for extra in text_list(profile.get("include_paths")) {
        project.add_library_folder(root.join(extra));
    }
    for line in text_list(profile.get("remappings")) {
        if let Some(remapping) = Remapping::parse(&line) {
            project.add_remapping(remapping);
        }
    }
    let version = profile
        .get("solc")
        .or_else(|| profile.get("solc_version"))
        .and_then(|item| item.as_str());
    if let Some(version) = version {
        project.settings.versions.push(version.to_string());
    }
    project.settings.evm_version = profile.get("evm_version").and_then(|item| item.as_str()).map(str::to_string);
    project.settings.optimizer_enabled = profile.get("optimizer").and_then(|item| item.as_bool());
    project.settings.optimizer_runs =
        profile.get("optimizer_runs").and_then(|item| item.as_integer()).map(|runs| runs as u32);
    project.settings.via_ir = profile.get("via_ir").and_then(|item| item.as_bool());
    for remapping in read_remapping_file(&root.join("remappings.txt")) {
        project.add_remapping(remapping);
    }
    for library in libraries {
        add_automatic_remappings(project, &root.join(library), 0);
    }
}

fn add_automatic_remappings(project: &mut Project, library_folder: &Path, depth: usize) {
    let Ok(entries) = std::fs::read_dir(library_folder) else { return };
    let mut folders: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).filter(|path| path.is_dir()).collect();
    folders.sort();
    for folder in folders {
        let Some(name) = folder.file_name().and_then(|item| item.to_str()).map(str::to_string) else { continue };
        if name.starts_with('.') {
            continue;
        }
        let target = ["src", "contracts"]
            .iter()
            .map(|inner| folder.join(inner))
            .find(|inner| inner.is_dir())
            .unwrap_or_else(|| folder.clone());
        let relative = target.strip_prefix(&project.root).unwrap_or(&target);
        let has_remapping = project.remappings.iter().any(|existing| existing.prefix == format!("{}/", name));
        if !has_remapping {
            project.add_remapping(Remapping {
                context: String::new(),
                prefix: format!("{}/", name),
                target: format!("{}/", relative.display()),
            });
        }
        for nested in read_remapping_file(&folder.join("remappings.txt")) {
            let target = folder.join(&nested.target);
            let relative = target.strip_prefix(&project.root).unwrap_or(&target);
            let already = project.remappings.iter().any(|existing| existing.prefix == nested.prefix);
            if !already && !nested.prefix.starts_with('.') {
                project.add_remapping(Remapping {
                    context: String::new(),
                    prefix: nested.prefix,
                    target: relative.display().to_string(),
                });
            }
        }
        if depth < 2 {
            add_automatic_remappings(project, &folder.join("lib"), depth + 1);
        }
    }
}
