import * as assert from 'node:assert';
import * as child_process from 'node:child_process';
import * as fs from 'node:fs';
import * as path from 'node:path';
import { test } from 'node:test';
import { DeploySession } from '../src/deploy/session';
import { findAnvil } from '../src/deploy/anvil';
import { CompiledContract } from '../src/commands';

const SOURCE = `// SPDX-License-Identifier: MIT
pragma solidity ^0.8.0;
contract Counter {
    uint256 public count;
    error TooBig(uint256 limit);
    event Bumped(uint256 value);
    constructor(uint256 start) { count = start; }
    function bump(uint256 by) external payable { if (by > 10) revert TooBig(10); count += by; emit Bumped(count); }
    function read() external view returns (uint256) { return count; }
}`;

function findSolc(): string | undefined {
  const folder = process.env.SOL_TEST_CACHE;
  if (!folder) return undefined;
  const solcFolder = path.join(folder, 'solc');
  if (!fs.existsSync(solcFolder)) return undefined;
  const file = fs.readdirSync(solcFolder).find((name) => name.startsWith('solc-'));
  return file ? path.join(solcFolder, file) : undefined;
}

function compileCounter(solc: string): CompiledContract {
  const input = {
    language: 'Solidity',
    sources: { 'Counter.sol': { content: SOURCE } },
    settings: { outputSelection: { '*': { '*': ['abi', 'evm.bytecode.object', 'evm.deployedBytecode.object'] } } },
  };
  const output = JSON.parse(child_process.execFileSync(solc, ['--standard-json'], { input: JSON.stringify(input) }).toString());
  const data = output.contracts['Counter.sol'].Counter;
  return {
    name: 'Counter', path: 'Counter.sol', uri: 'file:///Counter.sol', abi: data.abi,
    bytecode: data.evm.bytecode.object, deployedBytecode: data.evm.deployedBytecode.object,
    methodIdentifiers: {}, gasEstimates: null, storageLayout: null, devdoc: null, userdoc: null, metadata: '', sourceMap: '',
  };
}

test('deploys, calls and decodes reverts on anvil', async (context) => {
  const solc = findSolc();
  if (!solc || !findAnvil()) {
    context.skip('needs solc cache and anvil');
    return;
  }
  const contract = compileCounter(solc);
  const session = new DeploySession();
  await session.connect({ kind: 'anvil' });
  try {
    const accounts = await session.accounts();
    assert.ok(accounts.length >= 10);
    const from = accounts[0].address;
    assert.deepStrictEqual(session.constructorInputs(contract.abi).map((item) => item.type), ['uint256 start']);
    const deployed = await session.deploy(contract, ['5'], from, '0', 'wei', '');
    assert.match(deployed.address, /^0x[0-9a-fA-F]{40}$/);
    assert.strictEqual(await session.run(deployed, 'read()', [], from, '0', 'wei', ''), '5');
    await session.run(deployed, 'bump(uint256)', ['3'], from, '0', 'wei', '');
    assert.strictEqual(await session.run(deployed, 'read()', [], from, '0', 'wei', ''), '8');
    assert.ok(session.history[1].logs[0].startsWith('Bumped(8'));
    await assert.rejects(() => session.run(deployed, 'bump(uint256)', ['99'], from, '0', 'wei', ''), /TooBig\(10\)/);
    assert.strictEqual(session.functionsOf(contract.abi).find((item) => item.name === 'bump')?.mutability, 'payable');
  } finally {
    session.disconnect();
  }
});
