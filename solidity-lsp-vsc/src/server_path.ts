import * as fs from 'fs';
import * as path from 'path';
import * as vscode from 'vscode';

export function binaryName(): string {
  return process.platform === 'win32' ? 'solidity-lsp.exe' : 'solidity-lsp';
}

function makeExecutable(file: string): void {
  if (process.platform === 'win32') {
    return;
  }
  try {
    const mode = fs.statSync(file).mode;
    if ((mode & 0o111) !== 0o111) {
      fs.chmodSync(file, mode | 0o755);
    }
  } catch {
    return;
  }
}

export function findServer(context: vscode.ExtensionContext): string {
  const configured = vscode.workspace.getConfiguration('solidity').get<string>('server.path', '').trim();
  if (configured) {
    return configured;
  }
  const bundled = path.join(context.extensionPath, 'server', binaryName());
  if (fs.existsSync(bundled)) {
    makeExecutable(bundled);
    return bundled;
  }
  for (const profile of ['release', 'debug']) {
    const development = path.join(context.extensionPath, '..', 'solidity-lsp-rs', 'target', profile, binaryName());
    if (fs.existsSync(development)) {
      return path.normalize(development);
    }
  }
  return 'solidity-lsp';
}
