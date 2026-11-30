import * as vscode from 'vscode';
import { LanguageClient } from 'vscode-languageclient/node';
import { artifacts } from '../artifacts';
import { compile, CompiledContract } from '../commands';
import { DeploySession } from './session';

function reportError(error: unknown): void {
  void vscode.window.showErrorMessage((error as Error).message ?? String(error));
}

interface WebviewMessage {
  type: string;
  [key: string]: unknown;
}

export class DeployPanel {
  private static current: DeployPanel | undefined;
  private readonly session = new DeploySession();
  private selectedKey = '';
  private busy = '';
  private environment = { kind: 'anvil', url: '' };

  static open(context: vscode.ExtensionContext, client: LanguageClient, uri?: string, name?: string): DeployPanel {
    if (DeployPanel.current) {
      DeployPanel.current.panel.reveal(vscode.ViewColumn.Beside);
      if (uri && name) {
        DeployPanel.current.selectedKey = `${uri}#${name}`;
        void DeployPanel.current.refresh();
      }
      return DeployPanel.current;
    }
    const panel = vscode.window.createWebviewPanel('solidityDeploy', 'Solidity: Deploy & Run', vscode.ViewColumn.Beside, {
      enableScripts: true,
      retainContextWhenHidden: true,
      localResourceRoots: [vscode.Uri.joinPath(context.extensionUri, 'media')],
    });
    DeployPanel.current = new DeployPanel(context, client, panel);
    if (uri && name) {
      DeployPanel.current.selectedKey = `${uri}#${name}`;
    }
    return DeployPanel.current;
  }

  static activeSession(): DeploySession | undefined {
    return DeployPanel.current?.session;
  }

  private constructor(
    private readonly context: vscode.ExtensionContext,
    private readonly client: LanguageClient,
    private readonly panel: vscode.WebviewPanel,
  ) {
    const configured = vscode.workspace.getConfiguration('solidity').get<string>('deploy.rpcUrl', '').trim();
    if (configured) {
      this.environment = { kind: 'rpc', url: configured };
    }
    panel.webview.html = this.html();
    panel.webview.onDidReceiveMessage((message: WebviewMessage) => void this.handle(message));
    const subscription = artifacts.onDidChange(() => void this.refresh());
    panel.onDidDispose(() => {
      subscription.dispose();
      this.session.disconnect();
      DeployPanel.current = undefined;
    });
  }

  private html(): string {
    const webview = this.panel.webview;
    const script = webview.asWebviewUri(vscode.Uri.joinPath(this.context.extensionUri, 'media', 'deploy.js'));
    const style = webview.asWebviewUri(vscode.Uri.joinPath(this.context.extensionUri, 'media', 'deploy.css'));
    const nonce = Math.random().toString(36).slice(2);
    return `<!doctype html><html><head><meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src ${webview.cspSource}; script-src 'nonce-${nonce}';">
<link rel="stylesheet" href="${style}"><title>Deploy & Run</title></head>
<body><div id="app">Loading...</div><script nonce="${nonce}" src="${script}"></script></body></html>`;
  }

  private key(contract: CompiledContract): string {
    return `${contract.uri}#${contract.name}`;
  }

  private findContract(key: string): CompiledContract | undefined {
    return artifacts.deployable().find((item) => this.key(item) === key);
  }

  private async buildState(): Promise<unknown> {
    const contracts = artifacts.deployable().map((item) => ({
      key: this.key(item),
      name: item.name,
      file: item.path.split('/').pop(),
      inputs: this.safe(() => this.session.constructorInputs(item.abi), []),
    }));
    if (!this.selectedKey || !contracts.some((item) => item.key === this.selectedKey)) {
      this.selectedKey = contracts[0]?.key ?? '';
    }
    let accounts: unknown[] = [];
    if (this.session.provider) {
      accounts = await this.session.accounts().catch(() => []);
    }
    return {
      environment: this.environment,
      connected: Boolean(this.session.provider),
      url: this.session.url,
      chainId: this.session.chainId,
      accounts,
      contracts,
      selected: this.selectedKey,
      solcVersion: artifacts.version,
      busy: this.busy,
      deployed: this.session.deployed.map((item) => ({
        id: item.id,
        name: item.name,
        address: item.address,
        functions: this.safe(() => this.session.functionsOf(item.abi), []),
      })),
      history: this.session.history.slice(0, 40),
    };
  }

  private safe<T>(action: () => T, fallback: T): T {
    try {
      return action();
    } catch {
      return fallback;
    }
  }

  async refresh(): Promise<void> {
    void this.panel.webview.postMessage({ type: 'state', state: await this.buildState() });
  }

  private async work(label: string, action: () => Promise<void>): Promise<void> {
    this.busy = label;
    await this.refresh();
    try {
      await action();
    } catch (error) {
      reportError(error);
    }
    this.busy = '';
    await this.refresh();
  }

  private text(message: WebviewMessage, key: string): string {
    return String(message[key] ?? '');
  }

  private list(message: WebviewMessage, key: string): string[] {
    const value = message[key];
    return Array.isArray(value) ? value.map(String) : [];
  }

  private async handle(message: WebviewMessage): Promise<void> {
    switch (message.type) {
      case 'ready':
        await this.refresh();
        break;
      case 'select':
        this.selectedKey = this.text(message, 'key');
        await this.refresh();
        break;
      case 'connect':
        await this.work('Connecting', async () => {
          this.environment = { kind: this.text(message, 'kind'), url: this.text(message, 'url') };
          await this.session.connect(this.environment.kind === 'anvil' ? { kind: 'anvil' } : { kind: 'rpc', url: this.environment.url });
        });
        break;
      case 'compile':
        await this.work('Compiling', async () => {
          const report = await compile(this.client, false);
          if (report) {
            artifacts.update(report);
          }
        });
        break;
      case 'deploy':
        await this.work('Deploying', async () => {
          const contract = this.findContract(this.text(message, 'key'));
          if (!contract) {
            throw new Error('Compile first.');
          }
          await this.session.deploy(
            contract,
            this.list(message, 'args'),
            this.text(message, 'account'),
            this.text(message, 'amount'),
            this.text(message, 'unit'),
            this.text(message, 'gas'),
          );
        });
        break;
      case 'atAddress':
        await this.work('Loading', async () => {
          const contract = this.findContract(this.text(message, 'key'));
          if (!contract) {
            throw new Error('Compile first.');
          }
          this.session.addAtAddress(contract, this.text(message, 'address').trim());
        });
        break;
      case 'run':
        await this.runFunction(message);
        break;
      case 'remove':
        this.session.remove(Number(message.id));
        await this.refresh();
        break;
      case 'clearHistory':
        this.session.history = [];
        await this.refresh();
        break;
      case 'copy':
        await vscode.env.clipboard.writeText(this.text(message, 'text'));
        break;
      case 'debug':
        await vscode.commands.executeCommand('solidity.debugTransaction', this.text(message, 'hash'));
        break;
    }
  }

  private async runFunction(message: WebviewMessage): Promise<void> {
    const item = this.session.deployed.find((entry) => entry.id === Number(message.id));
    const id = Number(message.id);
    const signature = this.text(message, 'signature');
    if (!item) {
      return;
    }
    let text = '';
    let failed = false;
    try {
      text = await this.session.run(
        item,
        signature,
        this.list(message, 'args'),
        this.text(message, 'account'),
        this.text(message, 'amount'),
        this.text(message, 'unit'),
        this.text(message, 'gas'),
      );
    } catch (error) {
      text = (error as Error).message;
      failed = true;
    }
    void this.panel.webview.postMessage({ type: 'output', id, signature, text, failed });
    await this.refresh();
  }
}
