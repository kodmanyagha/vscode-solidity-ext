use std::path::Path;

fn walk(folder: &Path, files: &mut Vec<std::path::PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            walk(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "sol") {
            files.push(path);
        }
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = std::env::args().nth(1).ok_or("usage: parse_folder <folder>")?;
    let mut files = Vec::new();
    walk(Path::new(&folder), &mut files);
    let started = std::time::Instant::now();
    let mut failed = 0;
    let mut total_bytes = 0;
    for file in &files {
        let Ok(text) = std::fs::read_to_string(file) else { continue };
        total_bytes += text.len();
        let parsed = sol_syntax::parse(&text);
        if !parsed.errors.is_empty() {
            failed += 1;
            if failed <= 15 {
                let error = &parsed.errors[0];
                let line = text[..error.span.start as usize].matches('\n').count() + 1;
                println!("{}:{} {}", file.display(), line, error.message);
            }
        }
    }
    println!("files {} failed {} bytes {} time {:?}", files.len(), failed, total_bytes, started.elapsed());
    Ok(())
}
