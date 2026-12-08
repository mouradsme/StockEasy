import { describe, expect, it } from 'vitest';
import { fixed, lineTotals, parseFixed, roundDiv } from './money';

describe('integer money', () => {
  it('rounds ties away from zero', () => {
    expect(roundDiv(5n, 2n)).toBe(3n);
    expect(roundDiv(-5n, 2n)).toBe(-3n);
    expect(roundDiv(1n, 3n)).toBe(0n);
  });
  it('parses decimals without binary floating point', () => {
    expect(parseFixed('1.005')).toBe(101);
    expect(parseFixed('-1,005')).toBe(-101);
    expect(parseFixed('0.250', 3)).toBe(250);
    expect(fixed(-1)).toBe('-0.01');
    expect(() => parseFixed('1e5')).toThrow();
    expect(() => parseFixed('9007199254740992', 0)).toThrow();
  });
  it('derives tax and discount from tax-inclusive prices', () => {
    expect(lineTotals(11900, 1000, 1900)).toEqual({ ttc: 11900, ht: 10000, tax: 1900 });
    expect(lineTotals(11900, 250, 1900, 1000)).toEqual({ ttc: 2678, ht: 2250, tax: 428 });
    expect(() => lineTotals(10, 0)).toThrow();
  });
});