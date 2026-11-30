import * as vscode from 'vscode';
import { LanguageClient } from 'vscode-languageclient/node';

export interface CompiledContract {
  name: string;
  path: string;
  uri: string;
  abi: unknown[];
  bytecode: string;
  deployedBytecode: string;
  methodIdentifiers: Record<string, string>;
  gasEstimates: unknown;
  storageLayout: unknown;
  devdoc: unknown;
  userdoc: unknown;
  metadata: string;
  sourceMap: string;
  bytecodeSourceMap?: string;
}

export interface CompileReport {
  version: string;
  hasErrors: boolean;
  diagnostics: { path: string; level: string; message: string; code?: string }[];
  contracts: CompiledContract[];
  sources?: { id: number; path: string }[];
  sourceKeys?: Record<string, string>;
}

export function activeSolidityUri(): string | undefined {
  const editor = vscode.window.activeTextEditor;
  if (editor && editor.document.languageId === 'solidity') {
    return editor.document.uri.toString();
  }
  return undefined;
}

export async function runServerCommand<T>(client: LanguageClient, command: string, ...args: unknown[]): Promise<T> {
  const name = command.replace(/^solidity\./, 'solidity-lsp.');
  return client.sendRequest<T>('workspace/executeCommand', { command: name, arguments: args });
}

import { artifacts } from './artifacts';

export async function compile(client: LanguageClient, whole: boolean): Promise<CompileReport | undefined> {
  const uri = activeSolidityUri();
  if (!uri) {
    void vscode.window.showWarningMessage('Open a Solidity file first.');
    return undefined;
  }
  await vscode.workspace.saveAll(false);
  return vscode.window.withProgress({ location: vscode.ProgressLocation.Window, title: 'Solidity: compiling' }, async () => {
    try {
      const report = await runServerCommand<CompileReport>(client, whole ? 'solidity.compileProject' : 'solidity.compileFile', uri);
      artifacts.update(report);
      const errors = report.diagnostics.filter((item) => item.level === 'error').length;
      if (errors > 0) {
        void vscode.window.showErrorMessage(`Compile failed with ${errors} error${errors === 1 ? '' : 's'} (solc ${report.version}).`);
      } else {
        void vscode.window.setStatusBarMessage(`$(check) Compiled ${report.contracts.length} contracts with solc ${report.version}`, 5000);
      }
      return report;
    } catch (error) {
      void vscode.window.showErrorMessage(`Compile failed: ${String(error)}`);
      return undefined;
    }
  });
}

export async function showReferences(uri: string, position: { line: number; character: number }): Promise<void> {
  const target = vscode.Uri.parse(uri);
  const at = new vscode.Position(position.line, position.character);
  const locations = await vscode.commands.executeCommand<vscode.Location[]>('vscode.executeReferenceProvider', target, at);
  await vscode.commands.executeCommand('editor.action.showReferences', target, at, locations ?? []);
}

export async function showProjectInfo(client: LanguageClient, output: vscode.OutputChannel): Promise<void> {
  const uri = activeSolidityUri();
  if (!uri) {
    void vscode.window.showWarningMessage('Open a Solidity file first.');
    return;
  }
  const text = await runServerCommand<string>(client, 'solidity.projectInfo', uri);
  output.appendLine('');
  output.appendLine(text);
  output.show(true);
}

export async function projectTitle(client: LanguageClient, uri: string): Promise<string | undefined> {
  try {
    const text = await runServerCommand<string>(client, 'solidity.projectInfo', uri);
    const first = text.split('\n')[0] ?? '';
    return first.replace(/^Project:\s*/, '');
  } catch {
    return undefined;
  }
}
