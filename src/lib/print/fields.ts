import type { CompanyField, CustomerField, LineColumn, TotalField } from './types';

export const companyFields: readonly CompanyField[] = ['name', 'address', 'phone', 'email', 'taxId', 'nif', 'nis', 'rc', 'ai'];
export const customerFields: readonly CustomerField[] = [...companyFields, 'code'];
export const lineColumns: readonly LineColumn[] = ['sku', 'name', 'qty', 'unit', 'unitPrice', 'discount', 'taxRate', 'totalHt', 'totalTax', 'totalTtc'];
export const totalFields: readonly TotalField[] = ['totalHt', 'totalTax', 'totalTtc', 'paid', 'due'];
export const fields = [
  ...companyFields.map(field => `company.${field}`),
  ...customerFields.map(field => `customer.${field}`),
  'document.number', 'document.date', 'document.kind', 'document.status', 'document.note',
  ...totalFields.map(field => `document.${field}`),
  'document.amountInWords', 'document.currency',
] as const;

const allowed = new Set<string>(fields);
export function isAllowedField(field: string): boolean { return allowed.has(field); }
export const templateFields = fields;