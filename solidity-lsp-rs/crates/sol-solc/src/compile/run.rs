use serde_json::Value;
use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

pub fn run_solc(binary: &Path, input: &Value) -> Result<Value, String> {
    let mut child = Command::new(binary)
        .arg("--standard-json")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("cannot start solc: {}", error))?;
    let text = serde_json::to_vec(input).map_err(|error| error.to_string())?;
    let mut stdin = child.stdin.take().ok_or("cannot open solc input")?;
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&text);
    });
    let output = child.wait_with_output().map_err(|error| format!("solc failed: {}", error))?;
    let _ = writer.join();
    serde_json::from_slice(&output.stdout).map_err(|error| {
        let stderr = String::from_utf8_lossy(&output.stderr);
        format!("solc returned unreadable output: {} {}", error, stderr.trim())
    })
}
