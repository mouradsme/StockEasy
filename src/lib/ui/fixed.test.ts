import { describe, expect, it } from 'vitest';
import { parseInput } from './fixed';

describe('exact fixed-point input', () => {
  it('parses amounts and quantities without floating point multiplication', () => {
    expect(parseInput('0.29', 2)).toBe(29);
    expect(parseInput('1234,56', 2)).toBe(123456);
    expect(parseInput('0.250', 3)).toBe(250);
    expect(parseInput('1.', 2)).toBe(100);
    expect(parseInput('-0.01', 2)).toBe(-1);
  });
  it('accepts Arabic and Persian digits and the Arabic decimal separator', () => {
    expect(parseInput('١٢٫٣٤', 2)).toBe(1234);
    expect(parseInput('۱۲٫۳۴', 2)).toBe(1234);
  });
  it.each(['', '-', '1e3', 'Infinity', '1.001', '12 345', '1,2.3', '0x10'])('rejects ambiguous or overprecise input %s', text => {
    expect(() => parseInput(text, 2)).toThrow();
  });
  it('enforces integer bounds and safe integer limits', () => {
    expect(() => parseInput('-0.01', 2, 0)).toThrow();
    expect(() => parseInput('1.01', 2, 0, 100)).toThrow();
    expect(parseInput('90071992547409.91', 2)).toBe(Number.MAX_SAFE_INTEGER);
    expect(() => parseInput('90071992547409.92', 2)).toThrow();
  });
});