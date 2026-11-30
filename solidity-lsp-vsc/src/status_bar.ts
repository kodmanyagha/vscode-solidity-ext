import * as vscode from 'vscode';

export interface ServerStatus {
  state: string;
  text: string;
}

export class StatusBar {
  private readonly server: vscode.StatusBarItem;
  private readonly project: vscode.StatusBarItem;

  constructor() {
    this.server = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 10);
    this.server.command = 'solidity.showLog';
    this.project = vscode.window.createStatusBarItem(vscode.StatusBarAlignment.Left, 9);
    this.project.command = 'solidity.projectInfo';
    this.show('starting', 'Solidity starting');
  }

  show(state: string, text: string): void {
    const icons: Record<string, string> = {
      starting: '$(sync~spin)',
      indexing: '$(sync~spin)',
      compiling: '$(sync~spin)',
      progress: '$(cloud-download)',
      ready: '$(check)',
      ok: '$(check)',
      error: '$(error)',
      failed: '$(warning)',
      stopped: '$(circle-slash)',
    };
    this.server.text = `${icons[state] ?? '$(info)'} ${text}`;
    this.server.tooltip = 'Solidity language server';
    this.server.show();
  }

  showProject(title: string | undefined): void {
    if (!title) {
      this.project.hide();
      return;
    }
    this.project.text = `$(package) ${title}`;
    this.project.tooltip = 'Solidity project of the open file. Click for details.';
    this.project.show();
  }

  dispose(): void {
    this.server.dispose();
    this.project.dispose();
  }
}
