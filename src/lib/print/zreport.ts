import { fixed, integer } from '../money';
import { defaultTemplate } from './defaults';
import { render } from './render';
import { printText } from './translations';
import type { Paper, PrintData, PrintLine, RegisterReport, Template } from './types';

export function zReportData(report: RegisterReport, company: Record<string, string>, language = 'fr'): PrintData {
  const label = (key: string) => printText(key, language);
  const exact = (value: number) => {
    if (!Number.isSafeInteger(value)) throw new RangeError('errors.overflow');
    return BigInt(value);
  };
  const subtract = (left: number, right: number) => integer(exact(left) - exact(right));
  const decimals = Number(company['currency.decimals'] ?? '2');
  if (!Number.isInteger(decimals) || decimals < 0 || decimals > 4) throw new RangeError('errors.invalid');
  const totals = {
    totalHt: subtract(report.sales.totalHt, report.refunds.totalHt),
    totalTax: subtract(report.sales.totalTax, report.refunds.totalTax),
    totalTtc: subtract(report.sales.totalTtc, report.refunds.totalTtc),
  };
  const lines: PrintLine[] = [];
  function add(name: string, amount: number): void {
    if (!Number.isSafeInteger(amount)) throw new RangeError('errors.overflow');
    lines.push({ name, qty: 1000, sku: '', unit: '', unitPrice: amount, discount: 0, taxRate: 0, totalHt: amount, totalTax: 0, totalTtc: amount });
  }
  add(`${label('sales')} (${report.sales.count})`, report.sales.totalTtc);
  add(`${label('refunds')} (${report.refunds.count})`, report.refunds.totalTtc);
  add(label('netSales'), totals.totalTtc);
  add(label('openingFloat'), report.session.openingFloat);
  for (const payment of report.payments) add(`${label('paid')} / ${['cash', 'card', 'transfer', 'cheque', 'other'].includes(payment.method) ? label(payment.method) : label('other')}`, payment.amount);
  for (const kind of ['in', 'out'] as const) {
    const amount = report.cashMovements.filter(movement => movement.kind === kind).reduce((sum, movement) => sum + exact(movement.amount), 0n);
    add(label(kind === 'in' ? 'cashIn' : 'cashOut'), integer(amount));
  }
  add(label('expectedCash'), report.expected);
  if (report.counted !== null) add(label('countedCash'), report.counted);
  if (report.difference !== null) add(label('difference'), report.difference);
  const note = [
    `${label('register')}: ${report.session.registerId}`, `${label('session')}: ${report.session.id}`,
    `${label('openedAt')}: ${report.session.openedAt}`, `${label('openedBy')}: ${report.session.userId}`,
    ...(report.session.closedAt ? [`${label('closedAt')}: ${report.session.closedAt}`, `${label('closedBy')}: ${report.session.closedBy ?? ''}`] : []),
    `${label('totalHt')}: ${fixed(totals.totalHt, decimals)}`, `${label('totalTax')}: ${fixed(totals.totalTax, decimals)}`,
    report.session.note,
  ].filter(Boolean).join('\n');
  return {
    company,
    document: { kind: 'zreport', status: report.session.closedAt ? 'validated' : 'draft', number: String(report.session.id), date: report.session.closedAt ?? report.session.openedAt, ...totals, paid: 0, lines, note },
  };
}

export function renderZReport(report: RegisterReport, company: Record<string, string>, language = 'fr', paper: Paper = '80mm', stored?: Template): string {
  const template = stored ?? defaultTemplate(paper === '80mm' ? 'ticket' : 'invoice');
  if (!stored) template.blocks = [{ type: 'company' }, { type: 'heading' }, { type: 'lines', columns: ['name', 'totalTtc'] }, { type: 'text', content: '{{document.note}}' }];
  return render(template, zReportData(report, company, language), language);
}
export const renderZ = renderZReport;