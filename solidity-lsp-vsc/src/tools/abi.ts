import * as vscode from 'vscode';
import { artifacts } from '../artifacts';

export async function copyAbi(): Promise<void> {
  const contracts = artifacts.deployable().length > 0 ? artifacts.deployable() : artifacts.contracts;
  if (contracts.length === 0) {
    void vscode.window.showWarningMessage('Compile a file first.');
    return;
  }
  const picked = await vscode.window.showQuickPick(
    contracts.map((item) => ({ label: item.name, description: item.path, contract: item })),
    { placeHolder: 'Contract' },
  );
  if (!picked) {
    return;
  }
  await vscode.env.clipboard.writeText(JSON.stringify(picked.contract.abi, null, 2));
  void vscode.window.setStatusBarMessage(`ABI of ${picked.label} copied`, 3000);
}
