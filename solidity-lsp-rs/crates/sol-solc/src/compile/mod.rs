mod choose;
mod closure;
mod input;
mod output;
mod run;

pub use closure::{collect, collect_many, Closure, SourceUnit};
pub use input::{build_input, Mode};
pub use output::{CompileResult, CompiledContract, DiagnosticLevel, RelatedLocation, SolcDiagnostic};

use crate::store::SolcStore;
use crate::versions::Version;
use sol_project::Project;
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Request<'a> {
    pub project: &'a Project,
    pub entry: &'a Path,
    pub mode: Mode,
    pub solc_path: Option<PathBuf>,
    pub version: Option<String>,
}

pub struct Compiler {
    pub store: Arc<SolcStore>,
}

impl Compiler {
    pub fn new(store: Arc<SolcStore>) -> Compiler {
        Compiler { store }
    }

    pub fn compile(
        &self,
        request: &Request,
        read: &dyn Fn(&Path) -> Option<String>,
        progress: &dyn Fn(&str),
    ) -> Result<CompileResult, String> {
        self.compile_many(request, &[request.entry.to_path_buf()], read, progress)
    }

    pub fn compile_many(
        &self,
        request: &Request,
        entries: &[PathBuf],
        read: &dyn Fn(&Path) -> Option<String>,
        progress: &dyn Fn(&str),
    ) -> Result<CompileResult, String> {
        let closure = collect_many(request.project, entries, read);
        let (binary, version_text) = match &request.solc_path {
            Some(path) => (path.clone(), "custom".to_string()),
            None => {
                let wanted = match &request.version {
                    Some(text) => Version::parse(text).ok_or_else(|| format!("'{}' is not a version", text))?,
                    None => choose::choose_version(&request.project.settings.versions, &closure.pragmas, &self.store)?,
                };
                let path = self.store.ensure(&wanted, progress)?;
                (path, wanted.text())
            }
        };
        let input = build_input(&closure, &request.project.settings, request.mode, &[]);
        progress(&format!("Compiling with solc {}", version_text));
        let output = run::run_solc(&binary, &input)?;
        Ok(output::parse_output(&output, &closure, request.entry, &version_text))
    }
}
