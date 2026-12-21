import type { DocumentKind, Template } from './types';

export type PresetKind = DocumentKind | 'zreport';

export interface TemplatePreset {
  /** Stable identifier; also the translation key under templates.presets. */
  id: string;
  kind: PresetKind;
  template: Template;
}

const a4 = { top: 12, right: 12, bottom: 12, left: 12 };
const roll = { top: 4, right: 4, bottom: 4, left: 4 };

/**
 * Ready-made layouts offered when creating a template. They only use the template schema,
 * so every label prints in the template's language and no business text is hard-coded.
 */
export const templatePresets: readonly TemplatePreset[] = [
  {
    id: 'invoiceClassic', kind: 'invoice',
    template: { version: 1, paper: 'A4', margins: a4, blocks: [
      { type: 'company', fields: ['name', 'address', 'phone', 'email', 'nif', 'rc'], align: 'left' },
      { type: 'heading', align: 'right' },
      { type: 'customer', fields: ['name', 'address', 'phone', 'nif'] },
      { type: 'lines', columns: ['sku', 'name', 'qty', 'unitPrice', 'taxRate', 'totalHt', 'totalTtc'] },
      { type: 'totals', fields: ['totalHt', 'totalTax', 'totalTtc', 'paid', 'due'], words: true },
      { type: 'text', content: '{{document.note}}' },
      { type: 'footer', align: 'center' },
    ] },
  },
  {
    id: 'invoiceFiscal', kind: 'invoice',
    template: { version: 1, paper: 'A4', margins: { top: 10, right: 10, bottom: 12, left: 10 }, blocks: [
      { type: 'company', fields: ['name', 'address', 'phone', 'email', 'nif', 'nis', 'rc', 'ai'], align: 'left' },
      { type: 'heading', align: 'center' },
      { type: 'customer', fields: ['name', 'code', 'address', 'phone', 'nif', 'nis', 'rc', 'ai'] },
      { type: 'lines', columns: ['sku', 'name', 'qty', 'unit', 'unitPrice', 'discount', 'taxRate', 'totalHt', 'totalTax', 'totalTtc'] },
      { type: 'totals', fields: ['totalHt', 'totalTax', 'totalTtc', 'paid', 'due'], words: true },
      { type: 'text', content: '{{document.note}}' },
    ] },
  },
  {
    id: 'invoiceSimple', kind: 'invoice',
    template: { version: 1, paper: 'A4', margins: { top: 15, right: 15, bottom: 15, left: 15 }, blocks: [
      { type: 'company', fields: ['name', 'address', 'phone'], align: 'center' },
      { type: 'heading', align: 'center' },
      { type: 'customer', fields: ['name', 'address'] },
      { type: 'lines', columns: ['name', 'qty', 'unitPrice', 'totalTtc'] },
      { type: 'totals', fields: ['totalTtc', 'paid', 'due'] },
      { type: 'footer', align: 'center' },
    ] },
  },
  {
    id: 'ticketStandard', kind: 'ticket',
    template: { version: 1, paper: '80mm', margins: roll, blocks: [
      { type: 'company', fields: ['name', 'address', 'phone', 'nif'], align: 'center' },
      { type: 'heading', align: 'center' },
      { type: 'lines', columns: ['name', 'qty', 'totalTtc'] },
      { type: 'totals', fields: ['totalHt', 'totalTax', 'totalTtc', 'paid', 'due'] },
      { type: 'footer', align: 'center' },
    ] },
  },
  {
    // Half-sheet customer slip: client and date, account balance, bordered lines and a boxed amount to pay.
    id: 'ticketClient', kind: 'ticket',
    template: { version: 1, paper: 'A5', margins: { top: 8, right: 10, bottom: 8, left: 10 }, blocks: [
      { type: 'party' },
      { type: 'balance' },
      { type: 'lines', columns: ['sku', 'name', 'unit', 'qty', 'unitPrice', 'totalTtc'], framed: true },
      { type: 'summary' },
    ] },
  },
  {
    id: 'ticketCompact', kind: 'ticket',
    template: { version: 1, paper: '80mm', margins: { top: 2, right: 2, bottom: 2, left: 2 }, blocks: [
      { type: 'company', fields: ['name', 'phone'], align: 'center' },
      { type: 'heading', align: 'center' },
      { type: 'lines', columns: ['name', 'totalTtc'] },
      { type: 'totals', fields: ['totalTtc'] },
      { type: 'footer', align: 'center' },
    ] },
  },
  {
    id: 'deliveryNote', kind: 'delivery',
    template: { version: 1, paper: 'A4', margins: a4, blocks: [
      { type: 'company', fields: ['name', 'address', 'phone', 'rc'], align: 'left' },
      { type: 'heading', align: 'right' },
      { type: 'customer', fields: ['name', 'code', 'address', 'phone'] },
      { type: 'lines', columns: ['sku', 'name', 'qty', 'unit'] },
      { type: 'text', content: '{{document.note}}' },
      { type: 'footer', align: 'center' },
    ] },
  },
  {
    id: 'creditNote', kind: 'credit',
    template: { version: 1, paper: 'A4', margins: a4, blocks: [
      { type: 'company', fields: ['name', 'address', 'phone', 'nif', 'rc'], align: 'left' },
      { type: 'heading', align: 'right' },
      { type: 'customer', fields: ['name', 'address', 'nif'] },
      { type: 'lines', columns: ['sku', 'name', 'qty', 'unitPrice', 'taxRate', 'totalTtc'] },
      { type: 'totals', fields: ['totalHt', 'totalTax', 'totalTtc'], words: true },
      { type: 'text', content: '{{document.note}}' },
    ] },
  },
  {
    id: 'goodsReceipt', kind: 'receipt',
    template: { version: 1, paper: 'A4', margins: a4, blocks: [
      { type: 'company', fields: ['name', 'address'], align: 'left' },
      { type: 'heading', align: 'right' },
      { type: 'lines', columns: ['sku', 'name', 'qty', 'unit', 'unitPrice', 'totalTtc'] },
      { type: 'totals', fields: ['totalHt', 'totalTax', 'totalTtc'] },
      { type: 'text', content: '{{document.note}}' },
    ] },
  },
  {
    id: 'zReport', kind: 'zreport',
    template: { version: 1, paper: '80mm', margins: roll, blocks: [
      { type: 'company', fields: ['name', 'address'], align: 'center' },
      { type: 'heading', align: 'center' },
      { type: 'lines', columns: ['name', 'totalTtc'] },
      { type: 'text', content: '{{document.note}}' },
    ] },
  },
];

export function presetTemplate(id: string): Template | undefined {
  const preset = templatePresets.find(item => item.id === id);
  return preset ? structuredClone(preset.template) : undefined;
}
