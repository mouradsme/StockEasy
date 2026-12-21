import { describe, expect, it } from 'vitest';
import { dayMonth, displayDate, fromDisplay, toDisplay } from './dates';

describe('DD/MM/YYYY dates', () => {
  it('shows ISO dates day first', () => {
    expect(toDisplay('2026-12-21')).toBe('21/12/2026');
    expect(toDisplay('2026-01-05 14:30:00')).toBe('05/01/2026');
    expect(toDisplay('')).toBe('');
    expect(toDisplay(null)).toBe('');
  });

  it('reads typed dates day first, whatever the separator', () => {
    expect(fromDisplay('21/12/2026')).toBe('2026-12-21');
    expect(fromDisplay('1/2/2026')).toBe('2026-02-01');
    expect(fromDisplay('21-12-2026')).toBe('2026-12-21');
    expect(fromDisplay('21.12.26')).toBe('2026-12-21');
    expect(fromDisplay('21122026')).toBe('2026-12-21');
    expect(fromDisplay('٢١/١٢/٢٠٢٦')).toBe('2026-12-21');
    expect(fromDisplay('  ')).toBeNull();
  });

  it('refuses dates that do not exist', () => {
    expect(fromDisplay('31/02/2026')).toBeUndefined();
    expect(fromDisplay('29/02/2025')).toBeUndefined();
    expect(fromDisplay('29/02/2028')).toBe('2028-02-29');
    expect(fromDisplay('12/13/2026')).toBeUndefined();
    expect(fromDisplay('2026-12-21')).toBeUndefined();
    expect(fromDisplay('hello')).toBeUndefined();
  });

  it('waits for a four-digit year while typing', () => {
    expect(fromDisplay('2/1/20', true)).toBeUndefined();
    expect(fromDisplay('2/1/2026', true)).toBe('2026-01-02');
  });

  it('formats local dates', () => {
    expect(dayMonth(new Date(2026, 0, 5))).toBe('05/01');
    expect(displayDate(new Date(2026, 11, 21))).toBe('21/12/2026');
  });
});
