import * as child_process from 'child_process';
import * as fs from 'fs';
import * as path from 'path';
import * as vscode from 'vscode';
import { LanguageClient } from 'vscode-languageclient/node';
import { runServerCommand } from '../commands';

interface ForgeResult {
  status: string;
  reason: string | null;
  decoded_logs?: string[];
  kind?: { Unit?: { gas: number } };
}

type ForgeOutput = Record<string, { test_results?: Record<string, ForgeResult> }>;

export function parseContracts(text: string): { name: string; tests: { name: string; line: number }[]; line: number }[] {
  const result: { name: string; tests: { name: string; line: number }[]; line: number }[] = [];
  let current: { name: string; tests: { name: string; line: number }[]; line: number } | undefined;
  text.split('\n').forEach((line, index) => {
    const contract = line.match(/^\s*(?:abstract\s+)?contract\s+([A-Za-z_$][\w$]*)/);
    if (contract) {
      current = { name: contract[1], tests: [], line: index };
      result.push(current);
      return;
    }
    const test = line.match(/function\s+((?:test|invariant|statefulFuzz)\w*)\s*\(/);
    if (test && current) {
      current.tests.push({ name: test[1], line: index });
    }
  });
  return result.filter((item) => item.tests.length > 0);
}

async function projectRoot(client: LanguageClient, file: vscode.Uri): Promise<string | undefined> {
  const text = await runServerCommand<string>(client, 'solidity.projectInfo', file.toString());
  return text.split('\n').find((line) => line.startsWith('Root: '))?.slice(6);
}

export function registerTests(context: vscode.ExtensionContext, getClient: () => LanguageClient | undefined): void {
  const controller = vscode.tests.createTestController('solidityTests', 'Solidity');
  context.subscriptions.push(controller);

  const loadFile = async (uri: vscode.Uri): Promise<void> => {
    const text = (await vscode.workspace.openTextDocument(uri)).getText();
    const contracts = parseContracts(text);
    if (contracts.length === 0) {
      controller.items.delete(uri.toString());
      return;
    }
    const fileItem = controller.items.get(uri.toString()) ?? controller.createTestItem(uri.toString(), path.basename(uri.fsPath), uri);
    controller.items.add(fileItem);
    fileItem.children.replace(
      contracts.map((contract) => {
        const contractItem = controller.createTestItem(`${uri.toString()}|${contract.name}`, contract.name, uri);
        contractItem.range = new vscode.Range(contract.line, 0, contract.line, 0);
        contractItem.children.replace(
          contract.tests.map((test) => {
            const item = controller.createTestItem(`${uri.toString()}|${contract.name}|${test.name}`, test.name, uri);
            item.range = new vscode.Range(test.line, 0, test.line, 0);
            return item;
          }),
        );
        return contractItem;
      }),
    );
  };

  const discover = async (): Promise<void> => {
    const files = await vscode.workspace.findFiles('**/*.t.sol', '**/{node_modules,lib,out,cache}/**');
    await Promise.all(files.map(loadFile));
  };
  controller.resolveHandler = async () => discover();
  const watcher = vscode.workspace.createFileSystemWatcher('**/*.t.sol');
  watcher.onDidCreate(loadFile);
  watcher.onDidChange(loadFile);
  watcher.onDidDelete((uri) => controller.items.delete(uri.toString()));
  context.subscriptions.push(watcher);

  const run = async (request: vscode.TestRunRequest, token: vscode.CancellationToken): Promise<void> => {
    const client = getClient();
    const testRun = controller.createTestRun(request);
    const items: vscode.TestItem[] = [];
    const collect = (item: vscode.TestItem) => items.push(item);
    if (request.include) {
      request.include.forEach(collect);
    } else {
      controller.items.forEach(collect);
    }
    for (const item of items) {
      if (token.isCancellationRequested || !item.uri || !client) {
        continue;
      }
      await runItem(client, testRun, item, token);
    }
    testRun.end();
  };
  controller.createRunProfile('Run', vscode.TestRunProfileKind.Run, run, true);
}

function leaves(item: vscode.TestItem): vscode.TestItem[] {
  if (item.children.size === 0) {
    return [item];
  }
  const all: vscode.TestItem[] = [];
  item.children.forEach((child) => all.push(...leaves(child)));
  return all;
}

async function runItem(client: LanguageClient, testRun: vscode.TestRun, item: vscode.TestItem, token: vscode.CancellationToken): Promise<void> {
  const uri = item.uri as vscode.Uri;
  const root = await projectRoot(client, uri);
  const targets = leaves(item);
  if (!root || !fs.existsSync(path.join(root, 'foundry.toml'))) {
    targets.forEach((target) => testRun.errored(target, new vscode.TestMessage('Only Foundry projects are supported by the test explorer. Use the terminal for other frameworks.')));
    return;
  }
  const relative = path.relative(root, uri.fsPath);
  const parts = item.id.split('|');
  const args = ['test', '--json', '--match-path', relative];
  if (parts[1]) {
    args.push('--match-contract', `^${parts[1]}$`);
  }
  if (parts[2]) {
    args.push('--match-test', `^${parts[2]}$`);
  }
  targets.forEach((target) => testRun.started(target));
  const output = await new Promise<{ stdout: string; stderr: string }>((resolve) => {
    const child = child_process.spawn('forge', args, { cwd: root });
    let stdout = '';
    let stderr = '';
    child.stdout.on('data', (chunk) => (stdout += chunk));
    child.stderr.on('data', (chunk) => (stderr += chunk));
    child.on('error', (error) => resolve({ stdout: '', stderr: String(error) }));
    child.on('close', () => resolve({ stdout, stderr }));
    token.onCancellationRequested(() => child.kill());
  });
  let parsed: ForgeOutput | undefined;
  try {
    parsed = JSON.parse(output.stdout) as ForgeOutput;
  } catch {
    parsed = undefined;
  }
  if (!parsed) {
    testRun.appendOutput(output.stderr.replace(/\n/g, '\r\n'));
    targets.forEach((target) => testRun.errored(target, new vscode.TestMessage(output.stderr.trim() || 'forge did not return results')));
    return;
  }
  for (const [key, contract] of Object.entries(parsed)) {
    const contractName = key.split(':').pop();
    for (const [name, result] of Object.entries(contract.test_results ?? {})) {
      const plain = name.replace(/\(.*$/, '');
      const target = targets.find((candidate) => candidate.id.endsWith(`|${contractName}|${plain}`));
      if (!target) {
        continue;
      }
      const logs = (result.decoded_logs ?? []).join('\r\n');
      if (logs) {
        testRun.appendOutput(`${plain}\r\n${logs}\r\n`, undefined, target);
      }
      if (result.status === 'Success') {
        testRun.passed(target);
      } else {
        testRun.failed(target, new vscode.TestMessage(result.reason ?? 'test failed'));
      }
    }
  }
}
