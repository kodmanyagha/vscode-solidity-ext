import * as vscode from 'vscode';
import { LanguageClient, LanguageClientOptions, ServerOptions } from 'vscode-languageclient/node';
import { findServer } from './server_path';
import { ServerStatus, StatusBar } from './status_bar';

function settingsSection(): Record<string, unknown> {
  const configuration = vscode.workspace.getConfiguration('solidity');
  const read = (key: string) => configuration.get(key);
  return {
    solc: { path: read('solc.path'), version: read('solc.version') },
    compile: { onType: read('compile.onType'), delayMs: read('compile.delayMs'), fullOnSave: read('compile.fullOnSave') },
    roots: read('roots'),
    remappings: read('remappings'),
    formatter: read('formatter'),
    inlayHints: { enabled: read('inlayHints.enabled') },
    codeLens: { enabled: read('codeLens.enabled') },
    diagnostics: { unused: read('diagnostics.unused') },
    index: { dependencies: read('index.dependencies') },
    defaultLicense: read('defaultLicense'),
  };
}

export function createClient(context: vscode.ExtensionContext, output: vscode.OutputChannel, status: StatusBar): LanguageClient {
  const command = findServer(context);
  output.appendLine(`server: ${command}`);
  const serverOptions: ServerOptions = { command, args: [] };
  const clientOptions: LanguageClientOptions = {
    documentSelector: [{ scheme: 'file', language: 'solidity' }],
    outputChannel: output,
    initializationOptions: { solidity: settingsSection() },
    synchronize: { configurationSection: 'solidity' },
    middleware: {
      workspace: {
        configuration: () => [settingsSection()],
      },
    },
  };
  const client = new LanguageClient('solidity', 'Solidity', serverOptions, clientOptions);
  client.onNotification('solidity/status', (value: ServerStatus) => status.show(value.state, value.text));
  return client;
}

export function pushSettings(client: LanguageClient | undefined): void {
  if (!client) {
    return;
  }
  void client.sendNotification('workspace/didChangeConfiguration', { settings: { solidity: settingsSection() } });
}
