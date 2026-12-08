import { describe, expect, it } from 'vitest';
import { renderZReport, zReportData } from './zreport';
import type { RegisterReport } from './types';

function report(): RegisterReport {
  return {
    expected: 16500, counted: 16400, difference: -100,
    session: { id: 7, registerId: 2, userId: 1, openingFloat: 5000, openedAt: '2026-01-01', closedAt: '2026-01-02', closedBy: 1, expectedCash: 16500, countedCash: 16400, difference: -100, note: '<script>alert(1)</script>' },
    payments: [{ method: 'cash', amount: 11900 }],
    cashMovements: [{ id: 1, kind: 'out', amount: 400, reason: 'Expense', userId: 1, createdAt: '2026-01-01' }],
    sales: { count: 2, totalHt: 20000, totalTax: 3800, totalTtc: 23800 },
    refunds: { count: 1, totalHt: 10000, totalTax: 1900, totalTtc: 11900 },
  };
}
const company = { 'company.name': 'Test', 'currency.decimals': '2', 'currency.code': 'DZD' };

describe('Z report', () => {
  it('preserves supplied cash totals and derives net sales using exact integers', () => {
    const data = zReportData(report(), company, 'en');
    expect(data.document.totalTtc).toBe(11900);
    expect(data.document.totalTax).toBe(1900);
    expect(data.document.lines.some(line => line.totalTtc === 16500)).toBe(true);
    expect(data.document.lines.some(line => line.totalTtc === -100)).toBe(true);
    expect(data.document.status).toBe('validated');
  });
  it('does not invent a cash count on open sessions', () => {
    const open = report();
    open.counted = null;
    open.difference = null;
    open.session.closedAt = null;
    expect(zReportData(open, company).document.status).toBe('draft');
    expect(zReportData(open, company).document.lines).toHaveLength(zReportData(report(), company).document.lines.length - 2);
  });
  it('escapes report notes and supports RTL', () => {
    const html = renderZReport(report(), company, 'ar');
    expect(html).not.toContain('<script>');
    expect(html).toContain('&lt;script&gt;');
    expect(html).toContain('dir="rtl"');
  });
  it('rejects unsafe aggregate operands even if they cancel out', () => {
    const unsafe = report();
    unsafe.sales.totalTtc = Number.MAX_SAFE_INTEGER + 1;
    unsafe.refunds.totalTtc = Number.MAX_SAFE_INTEGER + 1;
    expect(() => zReportData(unsafe, company)).toThrow('errors.overflow');
  });
});