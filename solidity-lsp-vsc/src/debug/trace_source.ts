import { JsonRpcProvider } from 'ethers';
import { RawLog } from './timeline';

const STEP_TRACER = `{
  steps: [],
  step: function (log, db) {
    var stack = log.stack;
    var count = stack.length();
    var top = [];
    for (var index = 0; index < count && index < 8; index++) {
      top.push(stack.peek(index).toString(16));
    }
    this.steps.push({ pc: log.getPC(), op: log.op.toString(), gas: log.getGas(), cost: log.getCost(), depth: log.getDepth(), stack: top });
  },
  fault: function () {},
  result: function () { return this.steps; }
}`;

interface StepFromTracer {
  pc: number;
  op: string;
  gas: number;
  cost: number;
  depth: number;
  stack: string[];
}

export async function fetchLogs(provider: JsonRpcProvider, hash: string): Promise<{ logs: RawLog[]; failed: boolean }> {
  const standard = (await provider.send('debug_traceTransaction', [hash, { enableMemory: true }])) as { structLogs?: RawLog[]; failed?: boolean };
  if (standard.structLogs && standard.structLogs.length > 0) {
    return { logs: standard.structLogs, failed: Boolean(standard.failed) };
  }
  const steps = (await provider.send('debug_traceTransaction', [hash, { tracer: STEP_TRACER }])) as StepFromTracer[];
  const logs: RawLog[] = steps.map((step) => ({
    pc: step.pc,
    op: step.op,
    gas: step.gas,
    gasCost: step.cost,
    depth: step.depth,
    stack: [...step.stack].reverse().map((word) => '0x' + word),
  }));
  return { logs, failed: Boolean(standard.failed) };
}
