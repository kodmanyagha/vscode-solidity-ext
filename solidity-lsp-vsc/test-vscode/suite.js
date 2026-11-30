const assert = require('assert');
const path = require('path');
const vscode = require('vscode');

const workspace = process.env.SOL_WORKSPACE;

async function waitFor(label, check, timeout = 90000) {
  const started = Date.now();
  let last;
  while (Date.now() - started < timeout) {
    try {
      last = await check();
      if (last) return last;
    } catch (error) {
      last = error;
    }
    await new Promise((resolve) => setTimeout(resolve, 300));
  }
  throw new Error(`timeout: ${label} (${String(last)})`);
}

async function open(relative) {
  const uri = vscode.Uri.file(path.join(workspace, relative));
  const document = await vscode.workspace.openTextDocument(uri);
  await vscode.window.showTextDocument(document);
  return document;
}

function positionOf(document, text, delta = 0) {
  const offset = document.getText().indexOf(text);
  assert.ok(offset >= 0, `text not found: ${text}`);
  return document.positionAt(offset + delta);
}

async function run() {
  const extension = vscode.extensions.all.find((item) => item.id.endsWith('solidity-lsp-rs'));
  assert.ok(extension, 'extension is not loaded');
  await extension.activate();

  const token = await open('packages/contracts/contracts/Token.sol');
  await waitFor('document symbols', async () => {
    const symbols = await vscode.commands.executeCommand('vscode.executeDocumentSymbolProvider', token.uri);
    return symbols && symbols.length > 0;
  });
  console.log('ok symbols');

  const erc20 = positionOf(token, 'ERC20 {', 1);
  const definitions = await waitFor('definition into node_modules', async () => {
    const found = await vscode.commands.executeCommand('vscode.executeDefinitionProvider', token.uri, erc20);
    return found && found.length > 0 && found[0].uri.fsPath.includes('node_modules') ? found : undefined;
  });
  assert.ok(definitions[0].uri.fsPath.endsWith('ERC20.sol'));
  console.log('ok definition (hardhat project in a monorepo)');

  const hover = await vscode.commands.executeCommand('vscode.executeHoverProvider', token.uri, positionOf(token, '_mint(', 2));
  const hoverText = hover.flatMap((item) => item.contents).map((item) => (typeof item === 'string' ? item : item.value)).join('\n');
  assert.ok(hoverText.includes('_mint'), hoverText);
  console.log('ok hover');

  const completionPosition = positionOf(token, 'msg.sender;', 4);
  const completions = await vscode.commands.executeCommand('vscode.executeCompletionItemProvider', token.uri, completionPosition);
  assert.ok(completions.items.some((item) => (typeof item.label === 'string' ? item.label : item.label.label) === 'sender'));
  console.log('ok completion');

  const vault = await open('services/vault/src/Vault.sol');
  const forgeStd = await waitFor('definition into foundry lib', async () => {
    const found = await vscode.commands.executeCommand('vscode.executeDefinitionProvider', vault.uri, positionOf(vault, '{Test}', 2));
    return found && found.length > 0 && found[0].uri.fsPath.includes('forge-std') ? found : undefined;
  });
  assert.ok(forgeStd[0].uri.fsPath.endsWith('Test.sol'));
  console.log('ok definition (foundry project in the same workspace)');

  const edit = new vscode.WorkspaceEdit();
  edit.insert(vault.uri, positionOf(vault, 'uint256 public total;'), 'uint256 broken = ;\n    ');
  await vscode.workspace.applyEdit(edit);
  const diagnostics = await waitFor('solc diagnostics', async () => {
    const items = vscode.languages.getDiagnostics(vault.uri);
    return items.length > 0 ? items : undefined;
  });
  assert.ok(diagnostics.some((item) => item.severity === vscode.DiagnosticSeverity.Error));
  console.log('ok diagnostics', diagnostics.map((item) => item.message).join(' | '));

  const info = await vscode.commands.executeCommand('solidity.projectInfo');
  console.log('ok command', typeof info);
  const edits = await vscode.commands.executeCommand('vscode.executeFormatDocumentProvider', vault.uri, { tabSize: 4, insertSpaces: true });
  assert.ok(Array.isArray(edits) || edits === undefined);
  console.log('ok format');
}

module.exports = { run };
