import * as fs from 'fs';
import { decodeSourceMap, instructionIndexByPc, lineStarts, MapEntry, positionOf } from './source_map';

export interface RawLog {
  pc: number;
  op: string;
  gas: number;
  gasCost: number;
  depth: number;
  stack?: string[];
  memory?: string[];
}

export interface CodeInfo {
  name: string;
  bytecode: string;
  sourceMap: string;
}

export interface SourceInfo {
  id: number;
  path: string;
}

export interface Location {
  path: string;
  line: number;
  column: number;
}

export interface Step {
  log: RawLog;
  frame: number;
  location?: Location;
}

export interface Frame {
  id: number;
  parent: number;
  name: string;
}

interface Prepared {
  entries: MapEntry[];
  index: Int32Array;
  name: string;
}

const CALLS = new Set(['CALL', 'STATICCALL', 'DELEGATECALL', 'CALLCODE']);
const CREATES = new Set(['CREATE', 'CREATE2']);

function normalizeAddress(word: string | undefined): string {
  if (!word) {
    return '';
  }
  const clean = word.replace(/^0x/, '').padStart(64, '0');
  return '0x' + clean.slice(-40).toLowerCase();
}

export class Timeline {
  steps: Step[] = [];
  frames: Frame[] = [];
  private readonly texts = new Map<string, number[]>();

  constructor(
    logs: RawLog[],
    topCode: CodeInfo | undefined,
    private readonly codeByAddress: Map<string, CodeInfo>,
    private readonly sources: SourceInfo[],
  ) {
    this.build(logs, topCode);
  }

  private prepare(code: CodeInfo | undefined): Prepared | undefined {
    if (!code || !code.sourceMap) {
      return undefined;
    }
    return { entries: decodeSourceMap(code.sourceMap), index: instructionIndexByPc(code.bytecode), name: code.name };
  }

  private locate(prepared: Prepared | undefined, pc: number): Location | undefined {
    if (!prepared) {
      return undefined;
    }
    const instruction = prepared.index[pc];
    const entry = instruction === undefined ? undefined : prepared.entries[instruction];
    if (!entry || entry.file < 0 || entry.length === 0) {
      return undefined;
    }
    const source = this.sources.find((item) => item.id === entry.file);
    if (!source) {
      return undefined;
    }
    let starts = this.texts.get(source.path);
    if (!starts) {
      starts = lineStarts(fs.existsSync(source.path) ? fs.readFileSync(source.path, 'utf8') : '');
      this.texts.set(source.path, starts);
    }
    const position = positionOf(starts, entry.start);
    return { path: source.path, line: position.line, column: position.column };
  }

  private build(logs: RawLog[], topCode: CodeInfo | undefined): void {
    const cache = new Map<CodeInfo | undefined, Prepared | undefined>();
    const prepared = (code: CodeInfo | undefined) => {
      if (!cache.has(code)) {
        cache.set(code, this.prepare(code));
      }
      return cache.get(code);
    };
    const chain: { frame: number; code: CodeInfo | undefined; depth: number }[] = [];
    let previous: RawLog | undefined;
    for (const log of logs) {
      if (!previous || log.depth > previous.depth) {
        let code = topCode;
        if (previous) {
          const stack = previous.stack ?? [];
          code = CALLS.has(previous.op) ? this.codeByAddress.get(normalizeAddress(stack[stack.length - 2])) : undefined;
          if (CREATES.has(previous.op)) {
            code = undefined;
          }
        }
        const parent = chain.length > 0 ? chain[chain.length - 1].frame : -1;
        const id = this.frames.length;
        this.frames.push({ id, parent, name: code?.name ?? 'external code' });
        chain.push({ frame: id, code, depth: log.depth });
      }
      while (chain.length > 1 && chain[chain.length - 1].depth > log.depth) {
        chain.pop();
      }
      const top = chain[chain.length - 1];
      this.steps.push({ log, frame: top.frame, location: this.locate(prepared(top.code), log.pc) });
      previous = log;
    }
  }

  lastLocationOfFrame(frame: number, atStep: number): Location | undefined {
    for (let index = atStep; index >= 0; index--) {
      if (this.steps[index].frame === frame && this.steps[index].location) {
        return this.steps[index].location;
      }
    }
    return undefined;
  }
}
