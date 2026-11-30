use sol_index::Index;
use sol_project::ProjectSet;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

static COUNTER: AtomicUsize = AtomicUsize::new(0);

pub struct Workspace {
    pub root: PathBuf,
    pub index: Index,
}

pub fn cursor(text: &str) -> (String, usize) {
    let offset = text.find('|').expect("cursor marker");
    (text.replacen('|', "", 1), offset)
}

impl Workspace {
    pub fn new() -> Workspace {
        let number = COUNTER.fetch_add(1, Ordering::SeqCst);
        let root = std::env::temp_dir().join(format!("sol-index-test-{}-{}", std::process::id(), number));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let root = std::fs::canonicalize(&root).unwrap();
        let projects = Arc::new(ProjectSet::new());
        projects.set_workspace_folders(vec![root.clone()]);
        Workspace { root: root.clone(), index: Index::new(projects) }
    }

    pub fn write(&self, relative: &str, text: &str) -> PathBuf {
        let path = self.root.join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, text).unwrap();
        path
    }

    pub fn open(&self, relative: &str, text_with_cursor: &str) -> (PathBuf, usize) {
        let (text, offset) = cursor(text_with_cursor);
        let path = self.write(relative, &text);
        self.index.set_text(&path, &text);
        (path, offset)
    }
}

impl Default for Workspace {
    fn default() -> Self {
        Self::new()
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
