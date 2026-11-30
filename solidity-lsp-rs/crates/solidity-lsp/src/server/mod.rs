mod capabilities;
mod notifications;
mod requests;

use crate::convert::uri_to_path;
use crate::diagnostics::start_worker;
use crate::state::State;
use crossbeam_channel::unbounded;
use lsp_server::{Connection, Message};
use lsp_types::{InitializeParams, Registration, RegistrationParams, WatchKind};
use notifications::{apply_settings, handle_notification};
use std::sync::Arc;

pub fn run(connection: Connection) -> Result<(), Box<dyn std::error::Error + Sync + Send>> {
    let capabilities = serde_json::to_value(capabilities::server_capabilities())?;
    let initialize_value = connection.initialize(capabilities)?;
    let params: InitializeParams = serde_json::from_value(initialize_value)?;
    let (job_sender, job_receiver) = unbounded();
    let state = Arc::new(State::new(connection.sender.clone(), job_sender));
    start_worker(state.clone(), job_receiver);

    let mut folders = Vec::new();
    #[allow(deprecated)]
    if let Some(items) = &params.workspace_folders {
        folders.extend(items.iter().filter_map(|item| uri_to_path(&item.uri)));
    }
    #[allow(deprecated)]
    if folders.is_empty() {
        if let Some(root) = params.root_uri.as_ref().and_then(uri_to_path) {
            folders.push(root);
        }
    }
    state.projects.set_workspace_folders(folders);
    if let Some(options) = &params.initialization_options {
        apply_settings(&state, options);
    }
    tracing::info!("solidity-lsp started");

    register_watchers(&state);
    let indexing_state = state.clone();
    rayon::spawn(move || crate::workspace::index_workspace(&indexing_state));

    for message in &connection.receiver {
        match message {
            Message::Request(request) => {
                if connection.handle_shutdown(&request)? {
                    tracing::info!("shutdown");
                    return Ok(());
                }
                let worker_state = state.clone();
                rayon::spawn(move || requests::dispatch(&worker_state, request));
            }
            Message::Notification(notification) => {
                handle_notification(&state, &notification.method, notification.params);
            }
            Message::Response(_) => {}
        }
    }
    Ok(())
}

fn register_watchers(state: &State) {
    let patterns = [
        "**/*.sol",
        "**/foundry.toml",
        "**/remappings.txt",
        "**/package.json",
        "**/hardhat.config.*",
        "**/ape-config.*",
        "**/brownie-config.*",
        "**/truffle-config.js",
    ];
    let watchers: Vec<serde_json::Value> = patterns
        .iter()
        .map(|pattern| serde_json::json!({ "globPattern": pattern, "kind": (WatchKind::all().bits()) }))
        .collect();
    let registration = Registration {
        id: "solidity-lsp-watch".to_string(),
        method: "workspace/didChangeWatchedFiles".to_string(),
        register_options: Some(serde_json::json!({ "watchers": watchers })),
    };
    let params = RegistrationParams { registrations: vec![registration] };
    state.send(Message::Request(lsp_server::Request::new(
        state.next_request_id().into(),
        "client/registerCapability".to_string(),
        params,
    )));
}
