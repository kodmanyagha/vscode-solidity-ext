import { ParamType } from 'ethers';

export function parseValue(type: ParamType, text: string): unknown {
  const trimmed = text.trim();
  if (type.baseType === 'array' || type.baseType === 'tuple') {
    return JSON.parse(trimmed === '' ? (type.baseType === 'array' ? '[]' : '[]') : trimmed);
  }
  if (type.baseType === 'bool') {
    return trimmed === 'true' || trimmed === '1';
  }
  if (type.baseType.startsWith('uint') || type.baseType.startsWith('int')) {
    return BigInt(trimmed === '' ? '0' : trimmed.replace(/_/g, ''));
  }
  return trimmed;
}

export function parseArguments(inputs: readonly ParamType[], texts: string[]): unknown[] {
  return inputs.map((input, position) => parseValue(input, texts[position] ?? ''));
}

export function toPlain(value: unknown): unknown {
  if (typeof value === 'bigint') {
    return value.toString();
  }
  if (Array.isArray(value)) {
    return value.map(toPlain);
  }
  if (value && typeof value === 'object') {
    const entries = Object.entries(value as Record<string, unknown>).map(([key, item]) => [key, toPlain(item)]);
    return Object.fromEntries(entries);
  }
  return value;
}

export function describeResult(values: unknown[], names: (string | undefined)[]): string {
  const plain = values.map(toPlain);
  if (plain.length === 1) {
    return typeof plain[0] === 'string' ? (plain[0] as string) : JSON.stringify(plain[0]);
  }
  return plain.map((item, position) => `${names[position] || position}: ${typeof item === 'string' ? item : JSON.stringify(item)}`).join('\n');
}
