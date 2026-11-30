use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

struct Client {
    child: Child,
    stdin: ChildStdin,
    reader: BufReader<ChildStdout>,
    next_id: i64,
    notifications: Vec<Value>,
}

impl Client {
    fn start(cache: &PathBuf) -> Client {
        let mut child = Command::new(env!("CARGO_BIN_EXE_solidity-lsp"))
            .env("SOLIDITY_LSP_CACHE", cache)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let stdin = child.stdin.take().unwrap();
        let reader = BufReader::new(child.stdout.take().unwrap());
        Client { child, stdin, reader, next_id: 1, notifications: Vec::new() }
    }

    fn send(&mut self, value: Value) {
        let body = serde_json::to_string(&value).unwrap();
        write!(self.stdin, "Content-Length: {}\r\n\r\n{}", body.len(), body).unwrap();
        self.stdin.flush().unwrap();
    }

    fn read_message(&mut self) -> Value {
        let mut length = 0usize;
        loop {
            let mut line = String::new();
            self.reader.read_line(&mut line).unwrap();
            let line = line.trim();
            if line.is_empty() {
                break;
            }
            if let Some(value) = line.strip_prefix("Content-Length: ") {
                length = value.parse().unwrap();
            }
        }
        let mut body = vec![0u8; length];
        self.reader.read_exact(&mut body).unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    fn request(&mut self, method: &str, params: Value) -> Value {
        let id = self.next_id;
        self.next_id += 1;
        self.send(json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params }));
        loop {
            let message = self.read_message();
            if message.get("method").is_some() && message.get("id").is_some() {
                let reply_id = message["id"].clone();
                self.send(json!({ "jsonrpc": "2.0", "id": reply_id, "result": null }));
                continue;
            }
            if message.get("id") == Some(&json!(id)) {
                return message;
            }
            self.notifications.push(message);
        }
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(json!({ "jsonrpc": "2.0", "method": method, "params": params }));
    }

    fn wait_for(&mut self, method: &str, matches: impl Fn(&Value) -> bool) -> Value {
        if let Some(position) = self.notifications.iter().position(|item| item["method"] == method && matches(&item["params"])) {
            return self.notifications.remove(position)["params"].clone();
        }
        loop {
            let message = self.read_message();
            if message.get("method").is_some() && message.get("id").is_some() {
                let reply_id = message["id"].clone();
                self.send(json!({ "jsonrpc": "2.0", "id": reply_id, "result": null }));
                continue;
            }
            if message["method"] == method && matches(&message["params"]) {
                return message["params"].clone();
            }
            self.notifications.push(message);
        }
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

fn uri(path: &std::path::Path) -> String {
    format!("file://{}", path.display())
}

#[test]
fn full_session_over_stdio() {
    let root = std::fs::canonicalize(std::env::temp_dir()).unwrap().join(format!("solidity-lsp-protocol-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("src")).unwrap();
    std::fs::write(root.join("foundry.toml"), "[profile.default]\nsolc = \"0.8.24\"\n").unwrap();
    let token = "// SPDX-License-Identifier: MIT\npragma solidity ^0.8.0;\ninterface IToken { function balanceOf(address who) external view returns (uint256); }\n";
    std::fs::write(root.join("src/Token.sol"), token).unwrap();
    let vault_text = "// SPDX-License-Identifier: MIT\npragma solidity ^0.8.0;\nimport {IToken} from \"./Token.sol\";\ncontract Vault {\n    IToken token;\n    function f() external view returns (uint256) {\n        return token.balanceOf(msg.sender) + missing;\n    }\n}\n";
    let vault = root.join("src/Vault.sol");
    std::fs::write(&vault, vault_text).unwrap();
    let cache = root.join(".cache");
    let solc_cache = std::env::var_os("SOL_TEST_CACHE").map(PathBuf::from).unwrap_or(cache);

    let mut client = Client::start(&solc_cache);
    let reply = client.request("initialize", json!({ "processId": null, "rootUri": uri(&root), "workspaceFolders": [{ "uri": uri(&root), "name": "w" }], "capabilities": {} }));
    assert!(reply["result"]["capabilities"]["definitionProvider"].as_bool().unwrap());
    client.notify("initialized", json!({}));
    client.notify("textDocument/didOpen", json!({ "textDocument": { "uri": uri(&vault), "languageId": "solidity", "version": 1, "text": vault_text } }));

    let definition = client.request("textDocument/definition", json!({ "textDocument": { "uri": uri(&vault) }, "position": { "line": 6, "character": 22 } }));
    let found = &definition["result"][0];
    assert!(found["uri"].as_str().unwrap().ends_with("Token.sol"), "{}", definition);
    assert_eq!(found["range"]["start"]["line"], 2);

    let hover = client.request("textDocument/hover", json!({ "textDocument": { "uri": uri(&vault) }, "position": { "line": 6, "character": 22 } }));
    assert!(hover["result"]["contents"]["value"].as_str().unwrap().contains("balanceOf"));

    let completion = client.request("textDocument/completion", json!({ "textDocument": { "uri": uri(&vault) }, "position": { "line": 6, "character": 22 } }));
    assert!(completion["result"].as_array().is_some_and(|items| !items.is_empty()));

    let symbols = client.request("textDocument/documentSymbol", json!({ "textDocument": { "uri": uri(&vault) } }));
    assert_eq!(symbols["result"][0]["name"], "Vault");

    let tokens = client.request("textDocument/semanticTokens/full", json!({ "textDocument": { "uri": uri(&vault) } }));
    assert!(tokens["result"]["data"].as_array().is_some_and(|items| items.len() >= 5));

    let diagnostics = client.wait_for("textDocument/publishDiagnostics", |params| {
        params["uri"].as_str().is_some_and(|text| text.ends_with("Vault.sol"))
            && params["diagnostics"].as_array().is_some_and(|items| items.iter().any(|item| item["source"] == "solc"))
    });
    let messages: Vec<String> = diagnostics["diagnostics"].as_array().unwrap().iter().map(|item| item["message"].as_str().unwrap().to_string()).collect();
    assert!(messages.iter().any(|text| text.contains("Undeclared identifier")), "{:?}", messages);

    let actions = client.request("textDocument/codeAction", json!({
        "textDocument": { "uri": uri(&vault) },
        "range": { "start": { "line": 6, "character": 45 }, "end": { "line": 6, "character": 52 } },
        "context": { "diagnostics": diagnostics["diagnostics"].clone() }
    }));
    assert!(actions["result"].is_array());

    let formatted = client.request("textDocument/formatting", json!({ "textDocument": { "uri": uri(&vault) }, "options": { "tabSize": 4, "insertSpaces": true } }));
    assert!(formatted["result"].is_null() || formatted["result"].is_array());

    client.request("shutdown", json!(null));
    client.notify("exit", json!(null));
    let _ = std::fs::remove_dir_all(&root);
}
