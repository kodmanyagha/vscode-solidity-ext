import * as vscode from 'vscode';
import { Timeline } from './timeline';

interface Message {
  seq: number;
  type: string;
  command?: string;
  arguments?: any;
  request_seq?: number;
}

export type TimelineLoader = (hash: string, rpcUrl: string) => Promise<{ timeline: Timeline; failed: boolean }>;

export class SolidityDebugAdapter implements vscode.DebugAdapter {
  private readonly emitter = new vscode.EventEmitter<vscode.DebugProtocolMessage>();
  readonly onDidSendMessage = this.emitter.event;
  private sequence = 1;
  private timeline: Timeline | undefined;
  private failed = false;
  private current = 0;
  private breakpoints = new Map<string, Set<number>>();

  constructor(private readonly load: TimelineLoader) {}

  dispose(): void {
    this.emitter.dispose();
  }

  private send(message: Record<string, unknown>): void {
    this.emitter.fire({ seq: this.sequence++, ...message } as vscode.DebugProtocolMessage);
  }

  private respond(request: Message, body: unknown = {}, success = true, error?: string): void {
    this.send({ type: 'response', request_seq: request.seq, success, command: request.command, body, message: error });
  }

  private event(name: string, body: unknown = {}): void {
    this.send({ type: 'event', event: name, body });
  }

  handleMessage(raw: vscode.DebugProtocolMessage): void {
    const message = raw as unknown as Message;
    if (message.type !== 'request') {
      return;
    }
    void this.dispatch(message).catch((error) => this.respond(message, {}, false, String(error)));
  }

  private async dispatch(request: Message): Promise<void> {
    const args = request.arguments ?? {};
    switch (request.command) {
      case 'initialize':
        this.respond(request, { supportsConfigurationDoneRequest: true });
        this.event('initialized');
        break;
      case 'launch':
        await this.launch(request, args);
        break;
      case 'setBreakpoints': {
        const lines: number[] = (args.breakpoints ?? []).map((item: { line: number }) => item.line);
        this.breakpoints.set(args.source.path, new Set(lines));
        this.respond(request, { breakpoints: lines.map((line) => ({ verified: true, line })) });
        break;
      }
      case 'configurationDone':
        this.respond(request);
        this.begin();
        break;
      case 'threads':
        this.respond(request, { threads: [{ id: 1, name: 'EVM' }] });
        break;
      case 'stackTrace':
        this.respond(request, this.stackTrace());
        break;
      case 'scopes':
        this.respond(request, { scopes: [{ name: 'EVM', variablesReference: 1, expensive: false }, { name: 'Stack', variablesReference: 2, expensive: false }, { name: 'Memory', variablesReference: 3, expensive: true }] });
        break;
      case 'variables':
        this.respond(request, { variables: this.variables(args.variablesReference) });
        break;
      case 'next':
        this.respond(request);
        this.move('next');
        break;
      case 'stepIn':
        this.respond(request);
        this.move('in');
        break;
      case 'stepOut':
        this.respond(request);
        this.move('out');
        break;
      case 'continue':
        this.respond(request, { allThreadsContinued: true });
        this.move('continue');
        break;
      case 'disconnect':
      case 'terminate':
        this.respond(request);
        break;
      default:
        this.respond(request);
    }
  }

  private async launch(request: Message, args: { txHash?: string; rpcUrl?: string }): Promise<void> {
    if (!args.txHash || !args.rpcUrl) {
      this.respond(request, {}, false, 'txHash and rpcUrl are needed');
      return;
    }
    const loaded = await this.load(args.txHash, args.rpcUrl);
    this.timeline = loaded.timeline;
    this.failed = loaded.failed;
    this.respond(request);
  }

  private begin(): void {
    const first = this.nextKnown(-1);
    if (first < 0 || !this.timeline) {
      this.event('output', { category: 'console', output: 'No source locations were found for this transaction. Compile the contract before the debug run.\n' });
      this.event('terminated');
      return;
    }
    this.current = first;
    this.event('stopped', { reason: 'entry', threadId: 1 });
  }

  private nextKnown(from: number): number {
    const steps = this.timeline?.steps ?? [];
    for (let index = from + 1; index < steps.length; index++) {
      if (steps[index].location) {
        return index;
      }
    }
    return -1;
  }

  private sameLine(left: number, right: number): boolean {
    const a = this.timeline?.steps[left].location;
    const b = this.timeline?.steps[right].location;
    return Boolean(a && b && a.path === b.path && a.line === b.line);
  }

  private move(kind: 'next' | 'in' | 'out' | 'continue'): void {
    const steps = this.timeline?.steps ?? [];
    const start = this.current;
    const startDepth = steps[start].log.depth;
    for (let index = start + 1; index < steps.length; index++) {
      const step = steps[index];
      if (!step.location) {
        continue;
      }
      const sameLine = this.sameLine(start, index) && step.log.depth === startDepth;
      let stop = false;
      if (kind === 'next') {
        stop = step.log.depth <= startDepth && !sameLine;
      } else if (kind === 'in') {
        stop = !sameLine;
      } else if (kind === 'out') {
        stop = step.log.depth < startDepth;
      } else {
        const lines = this.breakpoints.get(step.location.path);
        stop = Boolean(lines?.has(step.location.line)) && !sameLine;
      }
      if (stop) {
        this.current = index;
        this.event('stopped', { reason: kind === 'continue' ? 'breakpoint' : 'step', threadId: 1 });
        return;
      }
    }
    if (this.failed) {
      this.event('output', { category: 'stderr', output: 'Transaction reverted.\n' });
    }
    this.event('terminated');
  }

  private stackTrace(): unknown {
    const timeline = this.timeline;
    if (!timeline) {
      return { stackFrames: [], totalFrames: 0 };
    }
    const frames = [];
    let frameId = timeline.steps[this.current].frame;
    while (frameId >= 0) {
      const frame = timeline.frames[frameId];
      const location = frameId === timeline.steps[this.current].frame ? timeline.steps[this.current].location : timeline.lastLocationOfFrame(frameId, this.current);
      frames.push({
        id: frameId,
        name: frame.name,
        source: location ? { name: location.path.split('/').pop(), path: location.path } : undefined,
        line: location?.line ?? 0,
        column: location?.column ?? 0,
      });
      frameId = frame.parent;
    }
    return { stackFrames: frames, totalFrames: frames.length };
  }

  private variables(reference: number): { name: string; value: string; variablesReference: number }[] {
    const step = this.timeline?.steps[this.current];
    if (!step) {
      return [];
    }
    const make = (name: string, value: string) => ({ name, value, variablesReference: 0 });
    if (reference === 1) {
      return [make('op', step.log.op), make('pc', String(step.log.pc)), make('gas', String(step.log.gas)), make('gasCost', String(step.log.gasCost)), make('depth', String(step.log.depth))];
    }
    if (reference === 2) {
      const stack = [...(step.log.stack ?? [])].reverse();
      return stack.map((word, position) => make(`[${position}]`, word.startsWith('0x') ? word : '0x' + word));
    }
    return (step.log.memory ?? []).map((word, position) => make('0x' + (position * 32).toString(16).padStart(4, '0'), '0x' + word));
  }
}
