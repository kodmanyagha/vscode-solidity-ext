use crate::framework::Framework;
use crate::remapping::Remapping;
use crate::settings::CompilerSettings;
use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct Project {
    pub root: PathBuf,
    pub frameworks: Vec<Framework>,
    pub source_folders: Vec<PathBuf>,
    pub library_folders: Vec<PathBuf>,
    pub package_stores: Vec<PathBuf>,
    pub remappings: Vec<Remapping>,
    pub settings: CompilerSettings,
    pub config_files: Vec<PathBuf>,
    pub notes: Vec<String>,
}

impl Project {
    pub fn empty(root: PathBuf) -> Project {
        Project {
            root,
            frameworks: Vec::new(),
            source_folders: Vec::new(),
            library_folders: Vec::new(),
            package_stores: Vec::new(),
            remappings: Vec::new(),
            settings: CompilerSettings::default(),
            config_files: Vec::new(),
            notes: Vec::new(),
        }
    }

    pub fn has(&self, framework: Framework) -> bool {
        self.frameworks.contains(&framework)
    }

    pub fn framework_title(&self) -> String {
        if self.frameworks.is_empty() {
            return Framework::Plain.title().to_string();
        }
        let titles: Vec<&str> = self.frameworks.iter().map(|item| item.title()).collect();
        titles.join(" + ")
    }

    pub fn add_remapping(&mut self, remapping: Remapping) {
        if !self.remappings.iter().any(|existing| existing == &remapping) {
            self.remappings.push(remapping);
        }
    }

    pub fn add_source_folder(&mut self, folder: PathBuf) {
        if !self.source_folders.contains(&folder) {
            self.source_folders.push(folder);
        }
    }

    pub fn add_library_folder(&mut self, folder: PathBuf) {
        if !self.library_folders.contains(&folder) {
            self.library_folders.push(folder);
        }
    }

    pub fn describe(&self) -> String {
        let mut lines = vec![
            format!("Project: {}", self.framework_title()),
            format!("Root: {}", self.root.display()),
        ];
        let folders = |label: &str, items: &[PathBuf]| {
            let names: Vec<String> = items.iter().map(|item| item.display().to_string()).collect();
            format!("{}: {}", label, names.join(", "))
        };
        lines.push(folders("Source folders", &self.source_folders));
        lines.push(folders("Library folders", &self.library_folders));
        lines.push(folders("Package stores", &self.package_stores));
        if !self.settings.versions.is_empty() {
            lines.push(format!("Solidity versions: {}", self.settings.versions.join(", ")));
        }
        for remapping in &self.remappings {
            lines.push(format!("Remapping: {}", remapping.to_text()));
        }
        for note in &self.notes {
            lines.push(format!("Note: {}", note));
        }
        lines.join("\n")
    }
}
