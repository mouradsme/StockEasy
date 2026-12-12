import type { HTMLInputAttributes } from 'svelte/elements';
import { parseFixed } from '../money';

export type FixedInputProps = Omit<HTMLInputAttributes, 'type' | 'value' | 'min' | 'max' | 'step' | 'oninput' | 'onchange' | 'onblur'> & {
  value?: number;
  decimals?: number;
  trim?: boolean;
  min?: number;
  max?: number;
  label?: string;
  onchange?: (value: number) => void;
};

export function parseInput(text: string, decimals: number, min?: number, max?: number): number {
  if (!Number.isInteger(decimals) || decimals < 0 || decimals > 6) throw new RangeError('errors.invalid');
  const normalized = text.trim()
    .replace(/[٠-٩]/g, digit => String(digit.charCodeAt(0) - 0x0660))
    .replace(/[۰-۹]/g, digit => String(digit.charCodeAt(0) - 0x06f0))
    .replace(/٫/g, '.')
    .replace(',', '.');
  const match = normalized.match(/^-?\d+(?:\.(\d*))?$/);
  if (!match || (match[1]?.length ?? 0) > decimals) throw new RangeError('errors.invalid');
  const parsed = parseFixed(normalized.replace(/\.$/, ''), decimals);
  if ((min !== undefined && (!Number.isSafeInteger(min) || parsed < min)) || (max !== undefined && (!Number.isSafeInteger(max) || parsed > max))) throw new RangeError('errors.invalid');
  return parsed;
}