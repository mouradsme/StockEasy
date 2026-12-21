import { printText } from './translations';
import type { DocumentKind, PrintData } from './types';

export function sampleData(kind: DocumentKind = 'invoice', language = 'fr'): PrintData {
  return {
    company: { 'company.name': printText('sampleCompany', language), 'company.address': printText('sampleAddress', language), 'company.phone': '000 000 000', 'company.nif': '000000000000000', 'currency.code': 'DZD', 'currency.symbol': 'DA', 'currency.decimals': '2' },
    customer: { name: printText('sampleCustomer', language), address: printText('sampleAddress', language), balance: 11900 },
    document: {
      kind, status: 'draft', number: 'EXAMPLE-0001', date: '2026-01-01', totalHt: 10000, totalTax: 1900, totalTtc: 11900, paid: 0,
      note: printText('sampleNotice', language),
      lines: [{ sku: 'EXAMPLE-01', name: printText('sampleProduct', language), unit: '', qty: 1000, unitPrice: 11900, discount: 0, taxRate: 1900, totalHt: 10000, totalTax: 1900, totalTtc: 11900 }],
    },
  };
}
export const sample = sampleData;