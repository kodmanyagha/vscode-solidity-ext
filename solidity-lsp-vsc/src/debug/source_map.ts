export interface MapEntry {
  start: number;
  length: number;
  file: number;
  jump: string;
}

export function decodeSourceMap(text: string): MapEntry[] {
  const entries: MapEntry[] = [];
  let previous: MapEntry = { start: 0, length: 0, file: -1, jump: '-' };
  for (const part of text.split(';')) {
    const fields = part.split(':');
    const current: MapEntry = { ...previous };
    if (fields[0]) {
      current.start = Number(fields[0]);
    }
    if (fields[1]) {
      current.length = Number(fields[1]);
    }
    if (fields[2]) {
      current.file = Number(fields[2]);
    }
    if (fields[3]) {
      current.jump = fields[3];
    }
    entries.push(current);
    previous = current;
  }
  return entries;
}

export function instructionIndexByPc(bytecodeHex: string): Int32Array {
  const hex = bytecodeHex.startsWith('0x') ? bytecodeHex.slice(2) : bytecodeHex;
  const length = hex.length / 2;
  const table = new Int32Array(length).fill(-1);
  let pc = 0;
  let index = 0;
  while (pc < length) {
    const opcode = parseInt(hex.slice(pc * 2, pc * 2 + 2), 16);
    table[pc] = index;
    pc += opcode >= 0x60 && opcode <= 0x7f ? 1 + (opcode - 0x5f) : 1;
    index += 1;
  }
  return table;
}

export function lineStarts(text: string): number[] {
  const starts = [0];
  for (let index = 0; index < text.length; index++) {
    if (text.charCodeAt(index) === 10) {
      starts.push(index + 1);
    }
  }
  return starts;
}

export function positionOf(starts: number[], offset: number): { line: number; column: number } {
  let low = 0;
  let high = starts.length - 1;
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (starts[middle] <= offset) {
      low = middle;
    } else {
      high = middle - 1;
    }
  }
  return { line: low + 1, column: offset - starts[low] + 1 };
}
