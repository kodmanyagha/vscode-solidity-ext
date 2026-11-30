import * as fs from 'fs';
import * as vscode from 'vscode';
import { artifacts } from '../artifacts';

export async function verifyContract(): Promise<void> {
  const contracts = artifacts.deployable();
  if (contracts.length === 0) {
    void vscode.window.showWarningMessage('Compile a file first.');
    return;
  }
  const picked = await vscode.window.showQuickPick(
    contracts.map((item) => ({ label: item.name, description: item.path, contract: item })),
    { placeHolder: 'Contract to verify' },
  );
  const address = picked && (await vscode.window.showInputBox({ prompt: 'Deployed address', placeHolder: '0x…' }));
  const chain = address && (await vscode.window.showInputBox({ prompt: 'Chain id', value: '1' }));
  if (!picked || !address || !chain) {
    return;
  }
  const files: Record<string, string> = { 'metadata.json': picked.contract.metadata };
  const metadata = JSON.parse(picked.contract.metadata) as { sources: Record<string, unknown> };
  for (const key of Object.keys(metadata.sources)) {
    const local = artifacts.sourceKeys[key];
    if (local && fs.existsSync(local)) {
      files[key] = fs.readFileSync(local, 'utf8');
    }
  }
  try {
    const response = await fetch('https://sourcify.dev/server/verify', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ address, chain, files }),
    });
    const body = (await response.json()) as { result?: { status?: string }[]; error?: string };
    if (response.ok) {
      void vscode.window.showInformationMessage(`Sourcify: ${body.result?.[0]?.status ?? 'done'}`);
    } else {
      void vscode.window.showErrorMessage(`Sourcify: ${body.error ?? response.statusText}`);
    }
  } catch (error) {
    void vscode.window.showErrorMessage(`Verification failed: ${String(error)}`);
  }
}
