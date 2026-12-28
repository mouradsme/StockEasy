import { fixed, integer } from '../money';
import { companyFields, customerFields, isAllowedField } from './fields';
import { validateTemplate } from './schema';
import { printLocale, printText } from './translations';
import { amountToWords } from './words';
import type { Block, LineColumn, PrintData, Template, TotalField } from './types';

export function escapeHtml(value: unknown): string {
  return String(value ?? '').replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;').replace(/'/g, '&#39;');
}

function own(record: Record<string, unknown>, key: string): unknown { return Object.prototype.hasOwnProperty.call(record, key) ? record[key] : undefined; }
function scalar(value: unknown): string { return typeof value === 'string' || typeof value === 'number' && Number.isFinite(value) ? String(value) : ''; }
/** 2026-11-22 → 22/11/2026, as printed on French and Algerian forms. */
function shortDate(value: string): string { const match = /^(\d{4})-(\d{2})-(\d{2})/.exec(value); return match ? `${match[3]}/${match[2]}/${match[1]}` : value; }
function safeInteger(value: unknown): number { if (!Number.isSafeInteger(value)) throw new RangeError('errors.overflow'); return value as number; }

export interface RenderOptions {
  /** Builder preview: tags each block with data-block, draws the page margins and keeps empty blocks selectable. */
  annotate?: boolean;
  /** Text shown in the builder for a block that prints nothing with the current data, by block type. */
  emptyLabels?: Partial<Record<Block['type'], string>>;
}

export function render(template: Template, data: PrintData, language = 'fr', options: RenderOptions = {}): string {
  const checked = validateTemplate(template);
  const selected = printLocale(language);
  const label = (key: string) => printText(key, selected.code);
  const document = data.document;
  if (!document || !data.company || typeof data.company !== 'object' || !Array.isArray(document.lines) || document.lines.length > 10000) throw new RangeError('errors.invalid');
  const decimalsText = own(data.company, 'currency.decimals') ?? '2';
  if (typeof decimalsText !== 'string' || !/^[0-4]$/.test(decimalsText)) throw new RangeError('errors.invalid');
  const decimals = Number(decimalsText);
  const currency = scalar(own(data.company, 'currency.symbol') ?? own(data.company, 'currency.code') ?? '');
  const money = (value: unknown) => `${fixed(safeInteger(value), decimals)}${currency ? ` ${currency}` : ''}`;
  const amountWords = () => amountToWords(safeInteger(document.totalTtc), selected.code, decimals, scalar(own(data.company, 'currency.code') ?? currency));
  const due = () => integer(BigInt(safeInteger(document.totalTtc)) - BigInt(safeInteger(document.paid)));
  const total = (field: TotalField) => money(field === 'due' ? due() : document[field]);
  const companyValue = (field: string) => scalar(own(data.company, `company.${field}`) ?? own(data.company, field));
  const customerValue = (field: string) => data.customer ? scalar(own(data.customer, field)) : '';
  const knownKinds = ['ticket', 'delivery', 'invoice', 'credit', 'receipt', 'zreport'];
  const title = knownKinds.includes(document.kind) ? label(document.kind) : label('title');

  function fieldValue(field: string): string {
    if (!isAllowedField(field)) throw new RangeError('errors.invalidTemplate');
    const [section, name] = field.split('.');
    if (section === 'company') return companyValue(name);
    if (section === 'customer') return customerValue(name);
    if (name === 'amountInWords') return amountWords();
    if (name === 'currency') return currency;
    if (['totalHt', 'totalTax', 'totalTtc', 'paid', 'due'].includes(name)) return total(name as TotalField);
    if (name === 'kind') return title;
    if (name === 'date') return shortDate(document.date);
    if (name === 'status') return document.status === 'draft' || document.status === 'cancelled' ? label(document.status) : '';
    return scalar(own(document as unknown as Record<string, unknown>, name));
  }

  function interpolate(text: string): string {
    return text.split(/(\{\{[^{}]+\}\})/g).map(part => part.startsWith('{{') ? escapeHtml(fieldValue(part.slice(2, -2).trim())) : escapeHtml(part)).join('');
  }

  const columnLabels: Record<LineColumn, string> = { sku: 'sku', name: 'label', qty: 'qty', unit: 'unit', unitPrice: 'unitPrice', discount: 'discount', taxRate: 'taxRate', totalHt: 'ht', totalTax: 'tax', totalTtc: 'ttc' };
  function lineValue(line: PrintData['document']['lines'][number], column: LineColumn): string {
    if (column === 'qty') return fixed(safeInteger(line.qty), 3);
    // A measured line counts pieces; its unit is printed with the measure after the name.
    if (column === 'unit' && line.measure) return '';
    if (column === 'name') return line.detail ? `${scalar(line.name)} ${scalar(line.detail)}` : scalar(line.name);
    if (column === 'discount' || column === 'taxRate') return `${fixed(safeInteger(line[column]), 2)}%`;
    if (['unitPrice', 'totalHt', 'totalTax', 'totalTtc'].includes(column)) return money(line[column]);
    return scalar(line[column]);
  }

  function blockHtml(block: Block): string {
    const alignment = 'align' in block && block.align ? ` align-${block.align}` : '';
    switch (block.type) {
      case 'company': return `<section class="company${alignment}">${(block.fields ?? companyFields).map(field => {
        const value = companyValue(field);
        return value ? `<div${field === 'name' ? ' class="company-name"' : ''}>${field === 'name' || field === 'address' ? '' : `${escapeHtml(label(field))}: `}${escapeHtml(value)}</div>` : '';
      }).join('')}</section>`;
      case 'heading': return `<header class="heading${alignment}"><h1>${block.text === undefined ? escapeHtml(title) : interpolate(block.text)}</h1><div>${escapeHtml(label('number'))}: ${escapeHtml(document.number ?? '')}</div><div>${escapeHtml(label('date'))}: ${escapeHtml(shortDate(document.date))}</div>${document.status === 'draft' || document.status === 'cancelled' ? `<strong class="document-status">${escapeHtml(label(document.status))}</strong>` : ''}</header>`;
      case 'customer': return data.customer ? `<section class="customer"><h2>${escapeHtml(label('customer'))}</h2>${(block.fields ?? customerFields).map(field => {
        const value = customerValue(field);
        return value ? `<div>${field === 'name' || field === 'address' ? '' : `${escapeHtml(label(field === 'code' ? 'number' : field))}: `}${escapeHtml(value)}</div>` : '';
      }).join('')}</section>` : '';
      case 'lines': {
        const columns: LineColumn[] = block.columns ?? ['name', 'qty', 'unitPrice', 'totalTtc'];
        return `<table class="lines${block.framed ? ' framed' : ''}"><thead><tr>${columns.map(column => `<th scope="col"${column === 'name' ? ' class="col-name"' : ''}>${escapeHtml(label(columnLabels[column]))}</th>`).join('')}</tr></thead><tbody>${document.lines.map(line => `<tr>${columns.map(column => `<td${['sku', 'name', 'unit'].includes(column) ? '' : ' class="number"'}>${escapeHtml(lineValue(line, column))}</td>`).join('')}</tr>`).join('')}</tbody></table>`;
      }
      case 'totals': {
        const selectedFields: TotalField[] = block.fields ?? ['totalHt', 'totalTax', 'totalTtc', 'paid', 'due'];
        return `<section class="totals"><dl>${selectedFields.map(field => `<div${field === 'totalTtc' ? ' class="grand-total"' : ''}><dt>${escapeHtml(label(field))}</dt><dd class="number">${escapeHtml(total(field))}</dd></div>`).join('')}</dl>${block.words ? `<p class="words">${escapeHtml(label('amountInWords'))}: ${escapeHtml(amountWords())}</p>` : ''}</section>`;
      }
      case 'text': return `<section class="text${alignment}">${interpolate(block.content)}</section>`;
      case 'party': return `<section class="party"><div><div class="party-label">${escapeHtml(label('customer'))} :</div><strong class="party-name">${escapeHtml(customerValue('name'))}</strong></div><div>${escapeHtml(label('date'))} : ${escapeHtml(shortDate(document.date))}</div></section>`;
      case 'balance': {
        const balance = data.customer ? own(data.customer, 'balance') : undefined;
        return `<section class="balance"><div>${typeof balance === 'number' ? `<strong>${escapeHtml(label('balance'))} : </strong><mark class="balance-amount">${escapeHtml(money(balance))}</mark>` : ''}</div><strong class="balance-number">${escapeHtml(document.number ?? '')}</strong></section>`;
      }
      case 'summary': return `<section class="summary"><div>${escapeHtml(label('itemCount'))} : ${document.lines.length}</div><div class="net"><span class="net-label">${escapeHtml(label('netToPay'))}</span><span class="net-amount number">${escapeHtml(money(document.totalTtc))}</span></div></section>`;
      case 'footer': return `<footer class="footer${alignment}">${block.content === undefined ? escapeHtml(label('thankYou')) : interpolate(block.content)}</footer>`;
    }
  }

  function annotatedHtml(block: Block, index: number): string {
    const html = blockHtml(block);
    if (!options.annotate) return html;
    if (!html || /^<(\w+)[^>]*><\/\1>$/.test(html)) return `<section class="empty-block" data-block="${index}">${escapeHtml(options.emptyLabels?.[block.type] ?? label(block.type))}</section>`;
    return html.replace(/^<(\w+)/, `<$1 data-block="${index}"`);
  }

  const { top, right, bottom, left } = checked.margins;
  const width = checked.paper === '80mm' ? 80 : 210;
  const css = `
    @page { size: ${checked.paper === 'A4' ? 'A4' : checked.paper === 'A5' ? 'A5 landscape' : 'auto'}; margin: ${top}mm ${right}mm ${bottom}mm ${left}mm; }
    * { box-sizing: border-box; } html { color: rgb(0 0 0); background: rgb(255 255 255); }
    body { font-family: Arial, Tahoma, sans-serif; font-size: ${checked.paper === '80mm' ? 10 : 11}pt; line-height: 1.4; width: ${width - left - right}mm; max-width: 100%; margin: 0 auto; overflow-wrap: anywhere; }
    section, header, footer { margin-block: 0 4mm; } h1 { font-size: 16pt; margin: 0 0 2mm; } h2 { font-size: 11pt; margin: 0 0 1mm; }
    .company-name { font-size: 14pt; font-weight: bold; } .company, .customer, .text, .footer { white-space: pre-wrap; }
    .align-left { text-align: left; } .align-center { text-align: center; } .align-right { text-align: right; }
    table { width: 100%; border-collapse: collapse; table-layout: fixed; margin-block: 3mm; }
    th, td { padding: 1.5mm 1mm; border-bottom: .2mm solid rgb(170 170 170); text-align: start; vertical-align: top; overflow-wrap: anywhere; }
    th { font-weight: bold; } thead { display: table-header-group; } tr { break-inside: avoid; }
    .number { text-align: end; font-variant-numeric: tabular-nums; unicode-bidi: isolate; }
    dl { margin: 0; } dl > div { display: flex; justify-content: space-between; gap: 3mm; padding-block: 1mm; } dt, dd { margin: 0; }
    .totals { break-inside: avoid; } .grand-total { font-weight: bold; border-top: .3mm solid rgb(0 0 0); }
    table.framed { border: .3mm solid rgb(0 0 0); } table.framed th { border: .3mm solid rgb(0 0 0); text-align: center; } table.framed td { border-bottom: 0; padding-block: .6mm; } table.framed .col-name { width: 34%; }
    .party { display: flex; justify-content: space-between; align-items: end; border-top: .2mm solid rgb(120 120 120); padding-top: 1mm; } .party-label { font-size: 10pt; } .party-name { font-size: 13pt; }
    .balance { display: flex; justify-content: space-between; align-items: end; margin-top: 10mm; } .balance-amount { background: rgb(240 255 80); padding: .3mm 1mm; font-weight: bold; } .balance-number { font-size: 12pt; }
    .summary { display: flex; justify-content: space-between; align-items: center; gap: 4mm; break-inside: avoid; } .net { display: flex; gap: 4mm; }
    .net-label, .net-amount { border: .4mm solid rgb(0 0 0); padding: 1mm 3mm; font-weight: bold; font-size: 13pt; } .net-label { min-width: 45mm; } .net-amount { min-width: 45mm; text-align: end; }
    .words { margin-block: 3mm; } .footer { font-size: 9pt; } .document-status { display: block; border: .3mm solid rgb(0 0 0); padding: 1mm; }
    @media screen { body { padding-block: 5mm; } }
  ` + (options.annotate ? `
    html { min-height: 100%; } body { width: auto; margin: ${top}mm ${right}mm ${bottom}mm ${left}mm; padding: 0; outline: .2mm dashed rgb(150 170 160 / 60%); outline-offset: 0; }
    [data-block] { cursor: pointer; border-radius: 1mm; outline: .35mm solid transparent; outline-offset: 1mm; transition: outline-color 120ms ease, background 120ms ease; }
    [data-block]:hover { outline-color: rgb(14 104 71 / 35%); }
    [data-block][data-selected] { outline-color: rgb(14 104 71); background: rgb(14 104 71 / 5%); }
    .empty-block { padding: 2mm; border: .3mm dashed rgb(150 160 155); color: rgb(110 120 115); font-size: 9pt; text-align: center; }
  ` : '');
  return `<!doctype html><html lang="${escapeHtml(selected.code)}" dir="${selected.dir}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><meta http-equiv="Content-Security-Policy" content="default-src 'none'; style-src 'unsafe-inline'; font-src 'none'; base-uri 'none'; form-action 'none'"><title>${escapeHtml(title)} ${escapeHtml(document.number ?? '')}</title><style>${css}</style></head><body>${checked.blocks.map(annotatedHtml).join('')}</body></html>`;
}