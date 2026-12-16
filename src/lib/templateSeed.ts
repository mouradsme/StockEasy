import { execute } from './api';
import { t, locale } from './i18n.svelte';
import { presetTemplate } from './print/presets';
import type { TemplateKind } from './printing';

/** The ready-made layout stored for each kind of document when the shop has none. */
const starters: Record<TemplateKind, string> = {
  ticket: 'ticketStandard',
  invoice: 'invoiceClassic',
  delivery: 'deliveryNote',
  credit: 'creditNote',
  receipt: 'goodsReceipt',
  zreport: 'zReport',
};

let running: Promise<number> | null = null;

/**
 * Makes sure every kind of document has a print template: any kind without one gets the matching
 * ready-made layout, named and printed in the current language and marked as the default.
 * Returns how many templates were added.
 */
export function ensureTemplates(): Promise<number> {
  running ??= (async () => {
    const existing = new Set((await execute<{ kind: TemplateKind }[]>('list_templates', { kind: null })).map(row => row.kind));
    let added = 0;
    for (const [kind, preset] of Object.entries(starters) as [TemplateKind, string][]) {
      const body = presetTemplate(preset);
      if (existing.has(kind) || !body) continue;
      await execute('save_template', { id: null, kind, name: t(`templates.presets.${preset}.name`), language: locale.code, body, isDefault: true });
      added++;
    }
    return added;
  })().finally(() => { running = null; });
  return running;
}
