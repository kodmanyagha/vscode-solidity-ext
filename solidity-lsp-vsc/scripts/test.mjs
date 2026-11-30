import { build } from 'esbuild';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import path from 'node:path';

const root = path.resolve(path.dirname(new URL(import.meta.url).pathname), '..');
const files = fs.readdirSync(path.join(root, 'test')).filter((name) => name.endsWith('.test.ts'));
const outFolder = path.join(root, 'out-test');
fs.rmSync(outFolder, { recursive: true, force: true });
await build({
  entryPoints: files.map((name) => path.join(root, 'test', name)),
  outdir: outFolder,
  bundle: true,
  platform: 'node',
  format: 'cjs',
  external: ['vscode'],
  logLevel: 'error',
});
const result = spawnSync(process.execPath, ['--test', ...files.map((name) => path.join(outFolder, name.replace('.ts', '.js')))], { stdio: 'inherit' });
process.exit(result.status ?? 1);
