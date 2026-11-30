# Solidity extension for VS Code (Rust + TypeScript)

- `solidity-lsp-rs/` – the language server in Rust (parser, project finder, index, solc runner, formatter, LSP).
- `solidity-lsp-vsc/` – the VS Code extension in TypeScript (client, Deploy & Run, debugger, test explorer).

## Build

```
cd solidity-lsp-rs && cargo build --release -p solidity-lsp
cd ../solidity-lsp-vsc && npm install && npm run compile
```

The extension finds the server in `server/`, then in `../solidity-lsp-rs/target/{release,debug}`, then in `PATH`.

## Test

```
cd solidity-lsp-rs && cargo test
cd solidity-lsp-vsc && npm test
cd solidity-lsp-vsc && xvfb-run -a npm run test:vscode
```
