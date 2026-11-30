import * as child_process from 'child_process';
import * as fs from 'fs';
import * as net from 'net';
import * as os from 'os';
import * as path from 'path';

export function findAnvil(): string | undefined {
  const name = process.platform === 'win32' ? 'anvil.exe' : 'anvil';
  const folders = (process.env.PATH ?? '').split(path.delimiter);
  folders.push(path.join(os.homedir(), '.foundry', 'bin'));
  for (const folder of folders) {
    const candidate = path.join(folder, name);
    if (folder && fs.existsSync(candidate)) {
      return candidate;
    }
  }
  return undefined;
}

function freePort(): Promise<number> {
  return new Promise((resolve, reject) => {
    const server = net.createServer();
    server.listen(0, '127.0.0.1', () => {
      const address = server.address();
      server.close(() => (address && typeof address === 'object' ? resolve(address.port) : reject(new Error('no port'))));
    });
    server.on('error', reject);
  });
}

async function waitUntilReady(url: string): Promise<void> {
  for (let attempt = 0; attempt < 50; attempt++) {
    try {
      const response = await fetch(url, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'eth_chainId', params: [] }),
      });
      if (response.ok) {
        return;
      }
    } catch {
      await new Promise((resolve) => setTimeout(resolve, 100));
    }
  }
  throw new Error('anvil did not start');
}

export interface RunningAnvil {
  url: string;
  stop(): void;
}

export async function startAnvil(binary: string): Promise<RunningAnvil> {
  const port = await freePort();
  const process_ = child_process.spawn(binary, ['--port', String(port), '--host', '127.0.0.1', '--silent'], { stdio: 'ignore' });
  const url = `http://127.0.0.1:${port}`;
  process_.on('error', () => undefined);
  try {
    await waitUntilReady(url);
  } catch (error) {
    process_.kill();
    throw error;
  }
  return { url, stop: () => process_.kill() };
}
