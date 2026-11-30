import * as vscode from 'vscode';
import { LanguageClient } from 'vscode-languageclient/node';
import { createClient, pushSettings } from './client';
import { activeSolidityUri, compile, projectTitle, runServerCommand, showProjectInfo, showReferences } from './commands';
import { DeployPanel } from './deploy/panel';
import { registerDebugger } from './debug/start';
import { StatusBar } from './status_bar';
import { copyAbi } from './tools/abi';
import { disposeAnalysis, runAnalysis } from './tools/analysis';
import { flattenFile } from './tools/flatten';
import { showInheritance } from './tools/graph';
import { registerTests } from './tools/tests';
import { verifyContract } from './tools/verify';

let client: LanguageClient | undefined;
let output: vscode.OutputChannel;
let status: StatusBar;

async function startClient(context: vscode.ExtensionContext): Promise<void> {
  client = createClient(context, output, status);
  try {
    await client.start();
  } catch (error) {
    status.show('failed', 'Solidity server failed');
    output.appendLine(String(error));
    void vscode.window.showErrorMessage(`Solidity server could not start: ${String(error)}`);
  }
}

async function restartClient(context: vscode.ExtensionContext): Promise<void> {
  if (client) {
    await client.stop().catch(() => undefined);
    client = undefined;
  }
  status.show('starting', 'Solidity starting');
  await startClient(context);
}

async function refreshProject(): Promise<void> {
  const uri = activeSolidityUri();
  if (!client || !uri) {
    status.showProject(undefined);
    return;
  }
  status.showProject(await projectTitle(client, uri));
}

function registerCommands(context: vscode.ExtensionContext): void {
  const add = (name: string, handler: (...args: any[]) => unknown) =>
    context.subscriptions.push(vscode.commands.registerCommand(name, handler));
  add('solidity.restartServer', () => restartClient(context));
  add('solidity.showLog', () => output.show(true));
  add('solidity.projectInfo', () => client && showProjectInfo(client, output));
  add('solidity.compileFile', () => client && compile(client, false));
  add('solidity.compileProject', () => client && compile(client, true));
  add('solidity.rescan', async () => {
    const uri = activeSolidityUri();
    if (client) {
      await runServerCommand(client, 'solidity.rescan', ...(uri ? [uri] : []));
      await refreshProject();
    }
  });
  add('solidity.openDeploy', async (uri?: string, name?: string) => {
    if (client) {
      if (uri && name) {
        await vscode.window.showTextDocument(vscode.Uri.parse(uri), { preserveFocus: true, preview: true });
        await compile(client, false);
      }
      DeployPanel.open(context, client, uri, name);
    }
  });
  add('solidity.analyze', () => client && runAnalysis(client));
  add('solidity.flattenFile', () => client && flattenFile(client));
  add('solidity.copyAbi', () => copyAbi());
  add('solidity.verifyContract', () => verifyContract());
  add('solidity.showInheritance', () => client && showInheritance(client));
  add('solidity.runTests', () => vscode.commands.executeCommand('workbench.view.testing.focus'));
  add('solidity.showReferences', (uri: string, position: { line: number; character: number }) => showReferences(uri, position));
}

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  output = vscode.window.createOutputChannel('Solidity');
  status = new StatusBar();
  context.subscriptions.push(output, { dispose: () => status.dispose() });
  registerCommands(context);
  registerDebugger(context);
  registerTests(context, () => client);
  context.subscriptions.push(
    vscode.window.onDidChangeActiveTextEditor(() => void refreshProject()),
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration('solidity.server.path')) {
        void restartClient(context);
      } else if (event.affectsConfiguration('solidity')) {
        pushSettings(client);
      }
    }),
  );
  await startClient(context);
  void refreshProject();
}

export async function deactivate(): Promise<void> {
  disposeAnalysis();
  await client?.stop();
}
