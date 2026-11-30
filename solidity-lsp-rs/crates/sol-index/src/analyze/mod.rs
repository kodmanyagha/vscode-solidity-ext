mod expressions;
mod result;
mod statements;
mod walker;

pub use expressions::Resolved;
pub use result::{Analysis, CallRecord, Captured, LocalVar, ResolvedUse, UseKind};
pub use walker::{analyze_file, scope_at, Walker};
