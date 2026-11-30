import * as vscode from 'vscode';
import { LanguageClient } from 'vscode-languageclient/node';
import { activeSolidityUri, runServerCommand } from '../commands';

interface Finding {
  range: vscode.Range;
  level: string;
  id: string;
  title: string;
  advice: string;
}

const collection = vscode.languages.createDiagnosticCollection('solidity-analysis');

function severityOf(level: string): vscode.DiagnosticSeverity {
  switch (level) {
    case 'high':
      return vscode.DiagnosticSeverity.Error;
    case 'medium':
      return vscode.DiagnosticSeverity.Warning;
    case 'low':
      return vscode.DiagnosticSeverity.Information;
    default:
      return vscode.DiagnosticSeverity.Hint;
  }
}

export async function runAnalysis(client: LanguageClient): Promise<void> {
  const uri = activeSolidityUri();
  if (!uri) {
    void vscode.window.showWarningMessage('Open a Solidity file first.');
    return;
  }
  const raw = await runServerCommand<{ range: vscode.Range; level: string; id: string; title: string; advice: string }[]>(client, 'solidity.analyze', uri);
  const diagnostics = raw.map((item: Finding) => {
    const range = new vscode.Range(item.range.start.line, item.range.start.character, item.range.end.line, item.range.end.character);
    const diagnostic = new vscode.Diagnostic(range, `${item.title}. ${item.advice}`, severityOf(item.level));
    diagnostic.source = 'sol-analysis';
    diagnostic.code = item.id;
    return diagnostic;
  });
  collection.set(vscode.Uri.parse(uri), diagnostics);
  void vscode.window.setStatusBarMessage(`Analysis: ${diagnostics.length} findings`, 4000);
}

export function disposeAnalysis(): void {
  collection.dispose();
}
