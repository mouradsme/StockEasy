import type { DocumentKind, Template } from './types';

export function defaultTemplate(kind: DocumentKind = 'invoice'): Template {
  const receipt = kind === 'ticket';
  return {
    version: 1,
    paper: receipt ? '80mm' : 'A4',
    margins: receipt ? { top: 4, right: 4, bottom: 4, left: 4 } : { top: 12, right: 12, bottom: 12, left: 12 },
    blocks: [
      { type: 'company', fields: ['name', 'address', 'phone', 'nif', 'rc'], align: receipt ? 'center' : 'left' },
      { type: 'heading' },
      { type: 'customer', fields: ['name', 'address', 'phone', 'nif'] },
      { type: 'lines', columns: receipt ? ['name', 'qty', 'totalTtc'] : ['sku', 'name', 'qty', 'unitPrice', 'taxRate', 'totalTtc'] },
      { type: 'totals', fields: ['totalHt', 'totalTax', 'totalTtc', 'paid', 'due'], words: !receipt },
      { type: 'text', content: '{{document.note}}' },
      { type: 'footer', align: 'center' },
    ],
  };
}

export const defaultTemplates: Record<DocumentKind, Template> = {
  ticket: defaultTemplate('ticket'), delivery: defaultTemplate('delivery'), invoice: defaultTemplate('invoice'),
  credit: defaultTemplate('credit'), receipt: defaultTemplate('receipt'),
};
export const defaults = defaultTemplates;