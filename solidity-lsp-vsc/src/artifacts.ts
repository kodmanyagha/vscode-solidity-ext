import * as vscode from 'vscode';
import { CompiledContract, CompileReport } from './commands';

class ArtifactStore {
  private readonly emitter = new vscode.EventEmitter<void>();
  readonly onDidChange = this.emitter.event;
  contracts: CompiledContract[] = [];
  version = '';
  sources: { id: number; path: string }[] = [];
  sourceKeys: Record<string, string> = {};

  update(report: CompileReport): void {
    if (report.contracts.length > 0) {
      this.contracts = report.contracts;
      this.version = report.version;
      this.sources = report.sources ?? [];
      this.sourceKeys = report.sourceKeys ?? {};
      this.emitter.fire();
    }
  }

  find(name: string, uri?: string): CompiledContract | undefined {
    const same = this.contracts.filter((item) => item.name === name);
    return same.find((item) => item.uri === uri) ?? same[0];
  }

  deployable(): CompiledContract[] {
    return this.contracts.filter((item) => item.bytecode.length > 2);
  }
}

export const artifacts = new ArtifactStore();
