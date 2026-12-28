import { execute } from './api';
import { can, session } from './session.svelte';
import { setting, saveSettings } from './settings.svelte';
import { t, locale } from './i18n.svelte';
import { presetTemplate } from './print/presets';
import type { TemplateKind } from './printing';

/** The ready-made layout stored for each kind of document when the shop has none. */
const starters: Record<TemplateKind, string> = {
  ticket: 'ticketClient',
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
    const stored = await execute<{ kind: TemplateKind; body: { blocks: { type: string }[] } }[]>('list_templates', { kind: null });
    const existing = new Set(stored.map(row => row.kind));
    let added = 0;
    for (const [kind, preset] of Object.entries(starters) as [TemplateKind, string][]) {
      const body = presetTemplate(preset);
      if (existing.has(kind) || !body || (kind === 'zreport' && session.noRegisters)) continue;
      await execute('save_template', { id: null, kind, name: t(`templates.presets.${preset}.name`), language: locale.code, body, isDefault: true });
      added++;
    }
    // Shops created before the customer slip existed get it once, as their default ticket.
    if (setting('templates.ticketClient', '1') !== '1') {
      const hasSlip = stored.some(row => row.kind === 'ticket' && row.body.blocks.some(block => block.type === 'summary'));
      const body = presetTemplate('ticketClient');
      if (!hasSlip && existing.has('ticket') && body) {
        await execute('save_template', { id: null, kind: 'ticket', name: t('templates.presets.ticketClient.name'), language: locale.code, body, isDefault: true });
        added++;
      }
      if (can('settings.edit')) await saveSettings({ 'templates.ticketClient': '1' }).catch(() => {});
    }
    return added;
  })().finally(() => { running = null; });
  return running;
}
