use sol_index::analyze::UseKind;
use sol_index::Index;
use sol_project::ProjectSet;
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Arc;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = PathBuf::from(std::env::args().nth(1).ok_or("usage: quality <folder>")?);
    let folder = std::fs::canonicalize(folder)?;
    let projects = Arc::new(ProjectSet::new());
    projects.set_workspace_folders(vec![folder.clone()]);
    let index = Index::new(projects);
    let started = std::time::Instant::now();
    let count = index.index_folder(&folder);
    println!("indexed {} files in {:?}", count, started.elapsed());
    let started = std::time::Instant::now();
    let mut total = 0usize;
    let mut missing = 0usize;
    let mut names: BTreeMap<String, usize> = BTreeMap::new();
    let mut shown = 0;
    for file in index.loaded_files() {
        let Some(analysis) = index.analysis(&file.path) else { continue };
        for item in &analysis.uses {
            if item.kind != UseKind::Reference {
                continue;
            }
            total += 1;
            if item.target.is_none() {
                missing += 1;
                let text = item.span.text(&file.text).to_string();
                *names.entry(text.clone()).or_default() += 1;
                if shown < 12 {
                    let line = file.text[..item.span.start as usize].matches('\n').count() + 1;
                    println!("  unresolved {} at {}:{}", text, file.path.display(), line);
                    shown += 1;
                }
            }
        }
    }
    println!("uses {} unresolved {} time {:?}", total, missing, started.elapsed());
    let mut top: Vec<(&String, &usize)> = names.iter().collect();
    top.sort_by(|left, right| right.1.cmp(left.1));
    for (name, count) in top.into_iter().take(25) {
        println!("{} {}", count, name);
    }
    Ok(())
}
