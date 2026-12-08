import { describe, expect, it } from 'vitest';
import { amountToWords, numberToWords } from './words';

describe('number to words', () => {
  it.each([
    [0, 'zéro'], [17, 'dix-sept'], [21, 'vingt et un'], [71, 'soixante et onze'], [80, 'quatre-vingts'],
    [81, 'quatre-vingt-un'], [99, 'quatre-vingt-dix-neuf'], [200, 'deux cents'], [201, 'deux cent un'],
    [1000, 'mille'], [80000, 'quatre-vingt mille'], [200000, 'deux cent mille'], [2000000, 'deux millions'],
    [80000000, 'quatre-vingts millions'], [-1001, 'moins mille un'], [1000000000000, 'un billion'],
  ])('French %s', (value, expected) => expect(numberToWords(value as number, 'fr')).toBe(expected));

  it.each([[0, 'zero'], [42, 'forty-two'], [101, 'one hundred one'], [1001, 'one thousand one'], [2000000, 'two million'], [-19, 'minus nineteen']])(
    'English %s', (value, expected) => expect(numberToWords(value as number, 'en')).toBe(expected),
  );
  it.each([
    [0, 'صفر'], [11, 'أحد عشر'], [12, 'اثنا عشر'], [21, 'واحد وعشرون'], [101, 'مائة وواحد'],
    [1000, 'ألف'], [2000, 'ألفان'], [3000, 'ثلاثة آلاف'], [11000, 'أحد عشر ألفًا'],
    [200000, 'مائتا ألف'], [1000000, 'مليون'], [2000000, 'مليونان'], [-5, 'سالب خمسة'],
  ])('Arabic %s', (value, expected) => expect(numberToWords(value as number, 'ar')).toBe(expected));

  it('supports the safe integer boundary without undefined scale names', () => {
    for (const language of ['fr', 'en', 'ar']) {
      expect(numberToWords(Number.MAX_SAFE_INTEGER, language)).not.toMatch(/undefined|NaN/);
      expect(() => numberToWords(Number.MAX_SAFE_INTEGER + 1, language)).toThrow();
      expect(() => numberToWords(1.5, language)).toThrow();
    }
  });
  it('formats minor units with an exact denominator, including negatives below one unit', () => {
    expect(amountToWords(12345, 'en', 2, 'DZD')).toBe('one hundred twenty-three DZD and forty-five/100');
    expect(amountToWords(-1, 'fr', 2, 'DZD')).toBe('moins zéro DZD et un/100');
    expect(amountToWords(123, 'en', 0)).toBe('one hundred twenty-three');
    expect(amountToWords(250, 'ar', 3)).toBe('صفر ومائتان وخمسون/1000');
    expect(() => amountToWords(1, 'fr', 5)).toThrow();
  });
});