import { describe, expect, it } from 'vitest';
import { defaultTemplate } from './defaults';
import { fields } from './fields';
import { render } from './render';
import { sampleData } from './sample';
import { presetTemplate } from './presets';
import { printText } from './translations';
import { parseTemplate, serializeTemplate, validateTemplate } from './schema';
import type { Template } from './types';

describe('safe template rendering', () => {
  it('escapes business values, template content, attributes, and literal script tags', () => {
    const data = sampleData();
    const attack = '<img src=x onerror="alert(1)"><script>bad()</script>&\'';
    data.company['company.name'] = attack;
    data.customer = { name: attack };
    data.document.lines[0].name = attack;
    data.document.number = attack;
    data.document.note = attack;
    const template = defaultTemplate();
    template.blocks.push({ type: 'text', content: attack + '{{company.name}}' });
    const html = render(template, data, 'en');
    expect(html).not.toContain('<img');
    expect(html).not.toContain('<script');
    expect(html).toContain('&lt;img src=x onerror=&quot;alert(1)&quot;&gt;');
    expect(html).toContain('&amp;&#39;');
    expect(html).toContain('Content-Security-Policy');
  });
  it('does not recursively evaluate placeholders supplied by a customer', () => {
    const data = sampleData();
    data.company['company.name'] = '{{document.totalTtc}}';
    const template: Template = { paper: 'A4', margins: { top: 0, right: 0, bottom: 0, left: 0 }, blocks: [{ type: 'text', content: '{{company.name}}' }] };
    expect(render(template, data)).toContain('{{document.totalTtc}}');
  });
  it.each(['company.__proto__', 'constructor.constructor', 'document.lines', 'customer.password', 'document.toString'])('rejects unknown field %s', field => {
    const template = defaultTemplate();
    template.blocks.push({ type: 'text', content: `{{${field}}}` });
    expect(() => render(template, sampleData())).toThrow('errors.invalidTemplate');
  });
  it('does not resolve inherited properties', () => {
    const data = sampleData();
    data.customer = Object.create({ name: 'inherited-value' }) as Record<string, unknown>;
    expect(render(defaultTemplate(), data)).not.toContain('inherited-value');
  });
  it('renders every explicitly allowed interpolation field', () => {
    const template = defaultTemplate();
    template.blocks = [{ type: 'text', content: fields.map(field => `{{${field}}}`).join('\n') }];
    expect(render(template, sampleData())).not.toMatch(/\{\{|undefined|NaN/);
  });
  it('renders Arabic RTL and keeps backend totals rather than recomputing line prices', () => {
    const data = sampleData('invoice', 'ar');
    data.document.lines[0].unitPrice = 9900;
    const html = render(defaultTemplate(), data, 'ar');
    expect(html).toContain('lang="ar" dir="rtl"');
    expect(html).toContain('119.00 DA');
    expect(html).toContain('99.00 DA');
  });
  it('formats exact safe integers and rejects unsafe totals', () => {
    const data = sampleData();
    data.document.totalTtc = Number.MAX_SAFE_INTEGER;
    expect(render(defaultTemplate(), data)).toContain('90071992547409.91 DA');
    data.document.totalTtc = Number.MAX_SAFE_INTEGER + 1;
    expect(() => render(defaultTemplate(), data)).toThrow('errors.overflow');
  });
  it('roundtrips defaults and marks samples as draft', () => {
    for (const kind of ['ticket', 'delivery', 'invoice', 'credit', 'receipt'] as const) {
      const template = defaultTemplate(kind);
      expect(parseTemplate(serializeTemplate(template))).toEqual(template);
      expect(sampleData(kind).document.status).toBe('draft');
      expect(render(template, sampleData(kind))).toContain('EXEMPLE');
    }
  });
});

describe('template schema', () => {
  it.each([
    { paper: 'A3' }, { style: 'color:red' }, { margins: { top: -1, left: 1, right: 1, bottom: 1 } },
    { margins: { top: 1.5, left: 1, right: 1, bottom: 1 } },
    { margins: { top: 1, left: 1, right: '1; bad', bottom: 1 } },
    { blocks: [{ type: 'html', content: '<script />' }] }, { blocks: [{ type: 'text', content: '{{unfinished' }] },
    { blocks: [{ type: 'lines', columns: ['__proto__'] }] }, { blocks: [{ type: 'company', fields: ['name', 'name'] }] },
    { blocks: [{ type: 'text', content: 'ok', align: 'left;bad' }] }, { blocks: [] },
  ])('rejects unsupported schema %#', override => {
    expect(() => validateTemplate({ ...defaultTemplate(), ...override })).toThrow('errors.invalidTemplate');
  });
  it('rejects invalid JSON, prototype properties and overflowing receipt margins', () => {
    expect(() => parseTemplate('{broken')).toThrow('errors.invalidTemplate');
    expect(() => parseTemplate('{"__proto__":{}}')).toThrow('errors.invalidTemplate');
    const template = defaultTemplate('ticket');
    template.margins.left = 35;
    template.margins.right = 35;
    expect(() => validateTemplate(template)).toThrow('errors.invalidTemplate');
  });
  it('annotates blocks for the visual builder only when asked', () => {
    const data = sampleData();
    data.customer = null;
    const template = defaultTemplate();
    expect(render(template, data, 'en')).not.toContain('data-block');
    const html = render(template, data, 'en', { annotate: true, emptyLabels: { customer: '<Customer>' } });
    template.blocks.forEach((_, index) => expect(html).toContain(`data-block="${index}"`));
    expect(html).toContain('class="empty-block" data-block="2">&lt;Customer&gt;</section>');
    data.company = { 'currency.decimals': '2' };
    expect(render(template, data, 'en', { annotate: true })).toContain('class="empty-block" data-block="0">Company</section>');
  });
});

describe('customer slip', () => {
  it('prints client, date, balance, number, line details, item count and the boxed amount to pay on A5 landscape', () => {
    const data = sampleData('ticket', 'fr');
    data.document.number = '269';
    data.document.date = '2026-11-22';
    data.document.lines[0].detail = '462Pcs';
    const html = render(presetTemplate('ticketClient')!, data, 'fr');
    expect(html).toContain('A5 landscape');
    expect(html).toContain('22/11/2026');
    expect(html).toContain('Solde');
    expect(html).toContain('119.00 DA');
    expect(html).toContain('>269<');
    expect(html).toContain(`${printText('sampleProduct', 'fr')} 462Pcs`);
    expect(html).toContain('Nombre d’articles : 1');
    expect(html).toContain('Net à payer');
  });
});
