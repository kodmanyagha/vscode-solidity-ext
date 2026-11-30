import * as vscode from 'vscode';
import { LanguageClient } from 'vscode-languageclient/node';
import { activeSolidityUri, runServerCommand } from '../commands';

interface GraphNode {
  id: string;
  name: string;
  kind: string;
  abstract: boolean;
}

interface Graph {
  nodes: GraphNode[];
  edges: { from: string; to: string }[];
}

function levels(graph: Graph): Map<string, number> {
  const result = new Map<string, number>();
  const basesOf = (id: string) => graph.edges.filter((edge) => edge.from === id).map((edge) => edge.to);
  const visit = (id: string, trail: Set<string>): number => {
    const known = result.get(id);
    if (known !== undefined) {
      return known;
    }
    if (trail.has(id)) {
      return 0;
    }
    trail.add(id);
    const bases = basesOf(id);
    const level = bases.length === 0 ? 0 : 1 + Math.max(...bases.map((base) => visit(base, trail)));
    result.set(id, level);
    return level;
  };
  graph.nodes.forEach((node) => visit(node.id, new Set()));
  return result;
}

export function renderSvg(graph: Graph): string {
  const level = levels(graph);
  const columns = new Map<number, GraphNode[]>();
  for (const node of graph.nodes) {
    const row = level.get(node.id) ?? 0;
    columns.set(row, [...(columns.get(row) ?? []), node]);
  }
  const width = 170;
  const height = 38;
  const gapX = 28;
  const gapY = 64;
  const maxRow = Math.max(0, ...columns.keys());
  const widest = Math.max(1, ...[...columns.values()].map((items) => items.length));
  const position = new Map<string, { x: number; y: number }>();
  for (const [row, items] of columns) {
    const total = items.length * width + (items.length - 1) * gapX;
    const full = widest * width + (widest - 1) * gapX;
    items.forEach((node, index) => {
      position.set(node.id, { x: 20 + (full - total) / 2 + index * (width + gapX), y: 20 + (maxRow - row) * (height + gapY) });
    });
  }
  const totalWidth = widest * (width + gapX) + 40;
  const totalHeight = (maxRow + 1) * (height + gapY) + 20;
  const lines = graph.edges
    .map((edge) => {
      const from = position.get(edge.from);
      const to = position.get(edge.to);
      if (!from || !to) {
        return '';
      }
      return `<line x1="${from.x + width / 2}" y1="${from.y}" x2="${to.x + width / 2}" y2="${to.y + height}" stroke="var(--vscode-editorLineNumber-foreground)" marker-end="url(#arrow)"/>`;
    })
    .join('');
  const boxes = graph.nodes
    .map((node) => {
      const at = position.get(node.id);
      if (!at) {
        return '';
      }
      const color = node.kind === 'interface' ? '#2f81f7' : node.kind === 'library' ? '#a371f7' : node.abstract ? '#d29922' : '#3fb950';
      const label = node.kind === 'interface' ? `«interface» ${node.name}` : node.name;
      return `<g><rect x="${at.x}" y="${at.y}" width="${width}" height="${height}" rx="5" fill="var(--vscode-editor-background)" stroke="${color}" stroke-width="2"/>
        <text x="${at.x + width / 2}" y="${at.y + height / 2 + 4}" text-anchor="middle" fill="var(--vscode-editor-foreground)" font-size="12">${label.replace(/&/g, '&amp;').replace(/</g, '&lt;')}</text></g>`;
    })
    .join('');
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${totalWidth}" height="${totalHeight}">
    <defs><marker id="arrow" markerWidth="8" markerHeight="8" refX="7" refY="4" orient="auto"><path d="M0,0 L8,4 L0,8 z" fill="var(--vscode-editorLineNumber-foreground)"/></marker></defs>
    ${lines}${boxes}</svg>`;
}

export async function showInheritance(client: LanguageClient): Promise<void> {
  const uri = activeSolidityUri();
  if (!uri) {
    void vscode.window.showWarningMessage('Open a Solidity file first.');
    return;
  }
  const graph = await runServerCommand<Graph>(client, 'solidity.inheritance', uri);
  const panel = vscode.window.createWebviewPanel('solidityInheritance', 'Inheritance', vscode.ViewColumn.Beside, {});
  panel.webview.html = `<!doctype html><html><body style="padding:16px;background:var(--vscode-editor-background)">${
    graph.nodes.length === 0 ? '<p>No contracts found.</p>' : renderSvg(graph)
  }</body></html>`;
}
