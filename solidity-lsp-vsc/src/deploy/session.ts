import { ContractFactory, FunctionFragment, Interface, JsonRpcProvider, formatEther, parseEther, parseUnits } from 'ethers';
import { CompiledContract } from '../commands';
import { findAnvil, RunningAnvil, startAnvil } from './anvil';
import { describeResult, parseArguments } from './values';

export interface AccountView {
  address: string;
  balance: string;
}

export interface FunctionView {
  signature: string;
  name: string;
  mutability: string;
  inputs: { name: string; type: string }[];
}

export interface DeployedContract {
  id: number;
  name: string;
  address: string;
  abi: unknown[];
  deployedBytecode: string;
  sourceMap: string;
  contractUri: string;
}

export interface HistoryItem {
  title: string;
  hash?: string;
  status: 'ok' | 'failed' | 'call';
  detail: string;
  gasUsed?: string;
  logs: string[];
}

export type Environment = { kind: 'anvil' } | { kind: 'rpc'; url: string };

export class DeploySession {
  provider: JsonRpcProvider | undefined;
  anvil: RunningAnvil | undefined;
  url = '';
  chainId = '';
  deployed: DeployedContract[] = [];
  history: HistoryItem[] = [];
  private nextId = 1;

  async connect(environment: Environment): Promise<void> {
    this.disconnect();
    let url: string;
    if (environment.kind === 'anvil') {
      const binary = findAnvil();
      if (!binary) {
        throw new Error('anvil was not found. Install Foundry (https://getfoundry.sh) or choose an RPC URL.');
      }
      this.anvil = await startAnvil(binary);
      url = this.anvil.url;
    } else {
      url = environment.url;
    }
    const provider = new JsonRpcProvider(url);
    const network = await provider.getNetwork();
    this.provider = provider;
    this.url = url;
    this.chainId = network.chainId.toString();
  }

  disconnect(): void {
    this.provider?.destroy();
    this.provider = undefined;
    this.anvil?.stop();
    this.anvil = undefined;
  }

  private need(): JsonRpcProvider {
    if (!this.provider) {
      throw new Error('Not connected.');
    }
    return this.provider;
  }

  async accounts(): Promise<AccountView[]> {
    const provider = this.need();
    const addresses = (await provider.send('eth_accounts', [])) as string[];
    const result: AccountView[] = [];
    for (const address of addresses) {
      result.push({ address, balance: formatEther(await provider.getBalance(address)) });
    }
    return result;
  }

  functionsOf(abi: unknown[]): FunctionView[] {
    const iface = new Interface(abi as never);
    const list: FunctionView[] = [];
    iface.forEachFunction((fragment: FunctionFragment) => {
      list.push({
        signature: fragment.format('sighash'),
        name: fragment.name,
        mutability: fragment.stateMutability,
        inputs: fragment.inputs.map((input) => ({ name: input.name, type: input.format('full') })),
      });
    });
    return list;
  }

  constructorInputs(abi: unknown[]): { name: string; type: string }[] {
    const iface = new Interface(abi as never);
    return iface.deploy.inputs.map((input) => ({ name: input.name, type: input.format('full') }));
  }

  private valueOf(amount: string, unit: string): bigint {
    const text = amount.trim() === '' ? '0' : amount.trim();
    if (unit === 'wei') {
      return BigInt(text);
    }
    if (unit === 'gwei') {
      return parseUnits(text, 'gwei');
    }
    return parseEther(text);
  }

  async deploy(contract: CompiledContract, args: string[], from: string, amount: string, unit: string, gasLimit: string): Promise<DeployedContract> {
    const provider = this.need();
    if (contract.bytecode.includes('__$')) {
      throw new Error(`${contract.name} uses libraries that are not linked. Deploy the libraries first and link them.`);
    }
    const signer = await provider.getSigner(from);
    const factory = new ContractFactory(contract.abi as never, '0x' + contract.bytecode, signer);
    const parsed = parseArguments(factory.interface.deploy.inputs, args);
    const overrides: Record<string, unknown> = { value: this.valueOf(amount, unit) };
    if (gasLimit.trim() !== '') {
      overrides.gasLimit = BigInt(gasLimit.trim());
    }
    try {
      const instance = await factory.deploy(...parsed, overrides);
      const receipt = await instance.deploymentTransaction()?.wait();
      const address = await instance.getAddress();
      this.history.unshift({
        title: `deploy ${contract.name}`,
        hash: receipt?.hash,
        status: 'ok',
        detail: `address ${address}`,
        gasUsed: receipt?.gasUsed.toString(),
        logs: [],
      });
      const item: DeployedContract = {
        id: this.nextId++,
        name: contract.name,
        address,
        abi: contract.abi,
        deployedBytecode: contract.deployedBytecode,
        sourceMap: contract.sourceMap,
        contractUri: contract.uri,
      };
      this.deployed.push(item);
      return item;
    } catch (error) {
      this.history.unshift({ title: `deploy ${contract.name}`, status: 'failed', detail: this.reason(error, factory.interface), logs: [] });
      throw error;
    }
  }

  addAtAddress(contract: CompiledContract, address: string): DeployedContract {
    const item: DeployedContract = {
      id: this.nextId++,
      name: contract.name,
      address,
      abi: contract.abi,
      deployedBytecode: contract.deployedBytecode,
      sourceMap: contract.sourceMap,
      contractUri: contract.uri,
    };
    this.deployed.push(item);
    return item;
  }

  remove(id: number): void {
    this.deployed = this.deployed.filter((item) => item.id !== id);
  }

  private reason(error: unknown, iface: Interface): string {
    const data = (error as { data?: string }).data;
    if (typeof data === 'string' && data.startsWith('0x')) {
      try {
        const parsed = iface.parseError(data);
        if (parsed) {
          return `reverted: ${parsed.name}(${parsed.args.map((item) => String(item)).join(', ')})`;
        }
      } catch {
        return `reverted with data ${data}`;
      }
    }
    const reason = (error as { reason?: string }).reason;
    return reason ? `reverted: ${reason}` : String((error as Error).message ?? error);
  }

  async run(item: DeployedContract, signature: string, args: string[], from: string, amount: string, unit: string, gasLimit: string): Promise<string> {
    const provider = this.need();
    const iface = new Interface(item.abi as never);
    const fragment = iface.getFunction(signature);
    if (!fragment) {
      throw new Error(`function ${signature} was not found`);
    }
    const data = iface.encodeFunctionData(fragment, parseArguments(fragment.inputs, args));
    const readOnly = fragment.stateMutability === 'view' || fragment.stateMutability === 'pure';
    try {
      if (readOnly) {
        const raw = await provider.call({ to: item.address, from, data });
        const decoded = iface.decodeFunctionResult(fragment, raw);
        const text = describeResult([...decoded], fragment.outputs.map((output) => output.name));
        this.history.unshift({ title: `call ${item.name}.${fragment.name}`, status: 'call', detail: text, logs: [] });
        return text;
      }
      const signer = await provider.getSigner(from);
      const request: Record<string, unknown> = { to: item.address, data, value: this.valueOf(amount, unit) };
      if (gasLimit.trim() !== '') {
        request.gasLimit = BigInt(gasLimit.trim());
      }
      const response = await signer.sendTransaction(request);
      const receipt = await response.wait();
      const logs = (receipt?.logs ?? []).map((log) => {
        try {
          const parsed = iface.parseLog(log);
          return parsed ? `${parsed.name}(${parsed.args.map((value) => String(value)).join(', ')})` : log.topics[0];
        } catch {
          return log.topics[0];
        }
      });
      const detail = `status ${receipt?.status === 1 ? 'success' : 'failed'}`;
      this.history.unshift({
        title: `${item.name}.${fragment.name}`,
        hash: receipt?.hash,
        status: receipt?.status === 1 ? 'ok' : 'failed',
        detail,
        gasUsed: receipt?.gasUsed.toString(),
        logs,
      });
      return detail;
    } catch (error) {
      const message = this.reason(error, iface);
      this.history.unshift({ title: `${item.name}.${fragment.name}`, status: 'failed', detail: message, logs: [] });
      throw new Error(message);
    }
  }
}
