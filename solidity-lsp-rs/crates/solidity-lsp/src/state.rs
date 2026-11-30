use crate::diagnostics::CompileJob;
use crate::settings::Settings;
use crossbeam_channel::Sender;
use lsp_server::Message;
use parking_lot::{Mutex, RwLock};
use rustc_hash::{FxHashMap, FxHashSet};
use sol_index::Index;
use sol_project::ProjectSet;
use sol_solc::{default_cache_folder, CompiledContract, Compiler, SolcDiagnostic, SolcStore};
use std::path::PathBuf;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::Arc;

pub struct State {
    pub index: Index,
    pub projects: Arc<ProjectSet>,
    pub compiler: Compiler,
    pub settings: RwLock<Settings>,
    pub sender: Sender<Message>,
    pub compile_queue: Sender<CompileJob>,
    pub solc_by_entry: Mutex<FxHashMap<PathBuf, Vec<SolcDiagnostic>>>,
    pub published: Mutex<FxHashSet<PathBuf>>,
    pub artifacts: Mutex<FxHashMap<PathBuf, Vec<CompiledContract>>>,
    next_id: AtomicI32,
}

impl State {
    pub fn new(sender: Sender<Message>, compile_queue: Sender<CompileJob>) -> State {
        let projects = Arc::new(ProjectSet::new());
        let store = Arc::new(SolcStore::new(default_cache_folder()));
        State {
            index: Index::new(projects.clone()),
            projects,
            compiler: Compiler::new(store),
            settings: RwLock::new(Settings::default()),
            sender,
            compile_queue,
            solc_by_entry: Mutex::new(FxHashMap::default()),
            published: Mutex::new(FxHashSet::default()),
            artifacts: Mutex::new(FxHashMap::default()),
            next_id: AtomicI32::new(1),
        }
    }

    pub fn next_request_id(&self) -> i32 {
        self.next_id.fetch_add(1, Ordering::SeqCst)
    }

    pub fn send(&self, message: Message) {
        let _ = self.sender.send(message);
    }

    pub fn notify(&self, method: &str, params: serde_json::Value) {
        self.send(Message::Notification(lsp_server::Notification { method: method.to_string(), params }));
    }

    pub fn status(&self, state: &str, text: &str) {
        self.notify("solidity/status", serde_json::json!({ "state": state, "text": text }));
    }
}
