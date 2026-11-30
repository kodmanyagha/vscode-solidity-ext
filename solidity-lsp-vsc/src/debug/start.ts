import { JsonRpcProvider } from 'ethers';
import * as vscode from 'vscode';
import { artifacts } from '../artifacts';
import { DeployPanel } from '../deploy/panel';
import { SolidityDebugAdapter, TimelineLoader } from './adapter';
import { CodeInfo, Timeline } from './timeline';
import { fetchLogs } from './trace_source';

const loadTimeline: TimelineLoader = async (hash, rpcUrl) => {
  const provider = new JsonRpcProvider(rpcUrl);
  try {
    const transaction = await provider.getTransaction(hash);
    if (!transaction) {
      throw new Error('transaction was not found');
    }
    const trace = await fetchLogs(provider, hash);
    const session = DeployPanel.activeSession();
    const byAddress = new Map<string, CodeInfo>();
    for (const item of session?.deployed ?? []) {
      byAddress.set(item.address.toLowerCase(), { name: item.name, bytecode: item.deployedBytecode, sourceMap: item.sourceMap });
    }
    let top: CodeInfo | undefined;
    if (transaction.to) {
      top = byAddress.get(transaction.to.toLowerCase());
    } else {
      const matches = artifacts.contracts.filter((item) => item.bytecode.length > 2 && transaction.data.toLowerCase().startsWith('0x' + item.bytecode.slice(0, 80).toLowerCase()));
      const chosen = matches[0];
      top = chosen ? { name: chosen.name, bytecode: chosen.bytecode, sourceMap: chosen.bytecodeSourceMap ?? '' } : undefined;
    }
    return { timeline: new Timeline(trace.logs, top, byAddress, artifacts.sources), failed: trace.failed };
  } finally {
    provider.destroy();
  }
};

export function registerDebugger(context: vscode.ExtensionContext): void {
  context.subscriptions.push(
    vscode.debug.registerDebugAdapterDescriptorFactory('solidity', {
      createDebugAdapterDescriptor: () => new vscode.DebugAdapterInlineImplementation(new SolidityDebugAdapter(loadTimeline)),
    }),
    vscode.commands.registerCommand('solidity.debugTransaction', async (hash?: string) => {
      const txHash = hash || (await vscode.window.showInputBox({ prompt: 'Transaction hash', placeHolder: '0x…' }));
      if (!txHash) {
        return;
      }
      const rpcUrl = DeployPanel.activeSession()?.url || vscode.workspace.getConfiguration('solidity').get<string>('deploy.rpcUrl', '');
      if (!rpcUrl) {
        void vscode.window.showWarningMessage('Connect Deploy & Run to a node first, or set solidity.deploy.rpcUrl.');
        return;
      }
      await vscode.debug.startDebugging(undefined, { type: 'solidity', name: 'Debug transaction', request: 'launch', txHash, rpcUrl });
    }),
  );
}
