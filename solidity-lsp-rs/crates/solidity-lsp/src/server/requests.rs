use crate::handlers;
use crate::state::State;
use lsp_server::{ErrorCode, Message, Request, Response};
use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use std::panic::{catch_unwind, AssertUnwindSafe};

fn run<P: DeserializeOwned, R: Serialize>(params: Value, handler: impl FnOnce(P) -> Option<R>) -> Result<Value, String> {
    let parsed: P = serde_json::from_value(params).map_err(|error| format!("bad parameters: {}", error))?;
    match handler(parsed) {
        Some(result) => serde_json::to_value(result).map_err(|error| error.to_string()),
        None => Ok(Value::Null),
    }
}

fn run_fallible<P: DeserializeOwned, R: Serialize>(
    params: Value,
    handler: impl FnOnce(P) -> Result<Option<R>, String>,
) -> Result<Value, String> {
    let parsed: P = serde_json::from_value(params).map_err(|error| format!("bad parameters: {}", error))?;
    match handler(parsed)? {
        Some(result) => serde_json::to_value(result).map_err(|error| error.to_string()),
        None => Ok(Value::Null),
    }
}

fn route(state: &State, method: &str, params: Value) -> Result<Value, String> {
    match method {
        "textDocument/completion" => run(params, |p| handlers::completion(state, p)),
        "textDocument/hover" => run(params, |p| handlers::hover(state, p)),
        "textDocument/signatureHelp" => run(params, |p| handlers::signature_help(state, p)),
        "textDocument/definition" => run(params, |p| handlers::definition(state, p)),
        "textDocument/typeDefinition" => run(params, |p| handlers::type_definition(state, p)),
        "textDocument/implementation" => run(params, |p| handlers::implementation(state, p)),
        "textDocument/references" => run(params, |p| handlers::references(state, p)),
        "textDocument/documentHighlight" => run(params, |p| handlers::highlights(state, p)),
        "textDocument/documentSymbol" => run(params, |p| handlers::document_symbols(state, p)),
        "workspace/symbol" => run(params, |p| handlers::workspace_symbols(state, p)),
        "textDocument/codeAction" => run(params, |p| handlers::code_actions(state, p)),
        "textDocument/codeLens" => run(params, |p| handlers::code_lenses(state, p)),
        "textDocument/formatting" => run(params, |p| handlers::format_document(state, p)),
        "textDocument/rangeFormatting" => run(params, |p| handlers::format_range(state, p)),
        "textDocument/prepareRename" => run(params, |p| handlers::prepare_rename(state, p)),
        "textDocument/rename" => run_fallible(params, |p| handlers::rename(state, p)),
        "textDocument/foldingRange" => run(params, |p| handlers::folding_ranges(state, p)),
        "textDocument/documentLink" => run(params, |p| handlers::document_links(state, p)),
        "textDocument/inlayHint" => run(params, |p| handlers::inlay_hints(state, p)),
        "textDocument/semanticTokens/full" => run(params, |p| handlers::semantic_tokens(state, p)),
        "workspace/executeCommand" => run_fallible(params, |p| handlers::execute_command(state, p).map(Some)),
        other => Err(format!("method not supported: {}", other)),
    }
}

pub fn dispatch(state: &State, request: Request) {
    let id = request.id.clone();
    let method = request.method.clone();
    let outcome = catch_unwind(AssertUnwindSafe(|| route(state, &method, request.params)));
    let response = match outcome {
        Ok(Ok(value)) => Response::new_ok(id, value),
        Ok(Err(message)) => Response::new_err(id, ErrorCode::RequestFailed as i32, message),
        Err(_) => {
            tracing::error!("handler panicked for {}", method);
            Response::new_err(id, ErrorCode::InternalError as i32, format!("internal error in {}", method))
        }
    };
    state.send(Message::Response(response));
}
