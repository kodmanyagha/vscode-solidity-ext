import * as vscode from 'vscode';
import { LanguageClient } from 'vscode-languageclient/node';
import { activeSolidityUri, runServerCommand } from '../commands';

export async function flattenFile(client: LanguageClient): Promise<void> {
  const uri = activeSolidityUri();
  if (!uri) {
    void vscode.window.showWarningMessage('Open a Solidity file first.');
    return;
  }
  try {
    const text = await runServerCommand<string>(client, 'solidity.flatten', uri);
    const document = await vscode.workspace.openTextDocument({ language: 'solidity', content: text });
    await vscode.window.showTextDocument(document, { preview: false });
  } catch (error) {
    void vscode.window.showErrorMessage(`Flatten failed: ${String(error)}`);
  }
}
