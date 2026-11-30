import * as assert from 'node:assert';
import * as child_process from 'node:child_process';
import * as fs from 'node:fs';
import * as os from 'node:os';
import * as path from 'node:path';
import { test } from 'node:test';
import { ContractFactory, JsonRpcProvider } from 'ethers';
import { findAnvil, startAnvil } from '../src/deploy/anvil';
import { Timeline } from '../src/debug/timeline';
import { fetchLogs } from '../src/debug/trace_source';
import { decodeSourceMap, instructionIndexByPc, lineStarts, positionOf } from '../src/debug/source_map';

const SOURCE = `// SPDX-License-Identifier: MIT
pragma solidity ^0.8.0;
contract Box {
    uint256 public value;
    function set(uint256 next) external {
        value = next;
        value += 1;
    }
}
`;

function findSolc(): string | undefined {
  const folder = process.env.SOL_TEST_CACHE;
  const solcFolder = folder && path.join(folder, 'solc');
  if (!solcFolder || !fs.existsSync(solcFolder)) return undefined;
  const file = fs.readdirSync(solcFolder).find((name) => name.startsWith('solc-'));
  return file ? path.join(solcFolder, file) : undefined;
}

test('source map pieces', () => {
  const entries = decodeSourceMap('1:2:0:-;;3:::i');
  assert.deepStrictEqual(entries.map((item) => [item.start, item.length, item.file, item.jump]), [[1, 2, 0, '-'], [1, 2, 0, '-'], [3, 2, 0, 'i']]);
  const table = instructionIndexByPc('6001600201');
  assert.deepStrictEqual([...table], [0, -1, 1, -1, 2]);
  assert.deepStrictEqual(positionOf(lineStarts('ab\ncd\n'), 4), { line: 2, column: 2 });
});

test('maps an anvil trace back to source lines', async (context) => {
  const solc = findSolc();
  const anvilPath = findAnvil();
  if (!solc || !anvilPath) {
    context.skip('needs solc cache and anvil');
    return;
  }
  const folder = fs.mkdtempSync(path.join(os.tmpdir(), 'sol-debug-'));
  const file = path.join(folder, 'Box.sol');
  fs.writeFileSync(file, SOURCE);
  const input = {
    language: 'Solidity',
    sources: { 'Box.sol': { content: SOURCE } },
    settings: { outputSelection: { '*': { '*': ['abi', 'evm.bytecode.object', 'evm.deployedBytecode.object', 'evm.deployedBytecode.sourceMap'] } } },
  };
  const output = JSON.parse(child_process.execFileSync(solc, ['--standard-json'], { input: JSON.stringify(input) }).toString());
  const data = output.contracts['Box.sol'].Box;
  const anvil = await startAnvil(anvilPath);
  const provider = new JsonRpcProvider(anvil.url);
  try {
    const signer = await provider.getSigner(0);
    const factory = new ContractFactory(data.abi, '0x' + data.evm.bytecode.object, signer);
    const box = await factory.deploy();
    await box.waitForDeployment();
    const address = (await box.getAddress()).toLowerCase();
    const response = await (box as any).set(7);
    const receipt = await response.wait();
    const trace = await fetchLogs(provider, receipt.hash);
    const code = { name: 'Box', bytecode: data.evm.deployedBytecode.object, sourceMap: data.evm.deployedBytecode.sourceMap };
    const timeline = new Timeline(trace.logs, code, new Map([[address, code]]), [{ id: 0, path: file }]);
    const lines = new Set(timeline.steps.filter((step) => step.location).map((step) => step.location!.line));
    assert.ok(lines.has(6), `line 6 missing in ${[...lines]}`);
    assert.ok(lines.has(7), `line 7 missing in ${[...lines]}`);
    assert.strictEqual(timeline.frames[0].name, 'Box');
  } finally {
    provider.destroy();
    anvil.stop();
    fs.rmSync(folder, { recursive: true, force: true });
  }
});
