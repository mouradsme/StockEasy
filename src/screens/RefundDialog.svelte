<script lang="ts">
  import { untrack } from 'svelte';
  import { X, RotateCcw, Printer, RefreshCw } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t, locale } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { fixed as formatFixed } from '../lib/money';
  import { setting } from '../lib/settings.svelte';
  import { defaultTemplate, render, printHtml, type PrintData, type PrintDocument, type PrintLine, type Template } from '../lib/print';
  import QtyInput from '../lib/ui/QtyInput.svelte';
  import { toast } from '../lib/ui/toast.svelte.ts';

  let { open = $bindable(false), sessionId, ticketId, onrefunded }: {
    open?: boolean; sessionId: number; ticketId: number; onrefunded?: () => void;
  } = $props();
  type Ticket = PrintDocument & { id: number; lines: (PrintLine & { id: number })[] };
  function fixed(value: number, decimals = Number(setting('currency.decimals', '2'))) { return formatFixed(value, decimals); }
  interface Selection { lineId: number; selected: boolean; qty: number }
  let element: HTMLDialogElement;
  const componentId = $props.id();
  const headingId = `${componentId}-title`;
  let ticket = $state<Ticket | null>(null);
  let selections = $state<Selection[]>([]);
  let method = $state('cash');
  let loading = $state(false);
  let pending = $state(false);
  let printing = $state(false);
  let error = $state('');
  let printError = $state('');
  let result = $state<{ id: number; number: string } | null>(null);
  let revision = 0;
  const busy = $derived(loading || pending || printing);
  const selected = $derived(selections.filter(line => line.selected));
  const allSelected = $derived(selections.length > 0 && selections.every(line => line.selected));

  async function load(id: number) {
    const request = ++revision;
    ticket = null;
    selections = [];
    result = null;
    error = '';
    printError = '';
    method = 'cash';
    if (!can('pos.refund')) { error = t('errors.denied'); return; }
    loading = true;
    try {
      const document = await execute<Ticket>('get_document', { id });
      if (request !== revision) return;
      if (document.kind !== 'ticket' || document.status !== 'validated') throw new Error('errors.invalidTransition');
      ticket = document;
      selections = document.lines.map(line => {
        if (line.id === undefined) throw new Error('errors.invalid');
        return { lineId: line.id, selected: true, qty: line.qty };
      });
    } catch (cause) { if (request === revision) error = formatError(cause); }
    finally { if (request === revision) loading = false; }
  }

  $effect(() => {
    if (open) {
      const id = ticketId;
      untrack(() => { void load(id); });
    }
    return () => { revision++; };
  });
  $effect(() => {
    if (!element) return;
    if (open && !element.open) element.showModal();
    else if (!open && element.open) element.close();
  });

  async function printCredit(id: number) {
    printing = true;
    printError = '';
    try {
      if (!can('documents.view')) throw new Error('errors.denied');
      const [data, templates] = await Promise.all([
        execute<PrintData>('document_print_data', { id }),
        execute<{ isDefault: boolean; body: Template; language: string }[]>('list_templates', { kind: 'credit' }),
      ]);
      const saved = templates.find(template => template.isDefault);
      await printHtml(render(saved?.body ?? defaultTemplate('credit'), data, saved?.language ?? locale.code));
    } catch (cause) { printError = formatError(cause); }
    finally { printing = false; }
  }

  async function refund() {
    if (busy || result || !ticket || !can('pos.refund') || !selected.length) return;
    if (!Number.isSafeInteger(sessionId) || sessionId <= 0) { error = t('errors.registerRequired'); return; }
    if (selected.some(selection => !Number.isSafeInteger(selection.qty) || selection.qty <= 0 || selection.qty > (ticket?.lines.find(line => line.id === selection.lineId)?.qty ?? 0))) {
      error = t('errors.invalidQuantity'); return;
    }
    pending = true;
    error = '';
    let created: { id: number; number: string };
    try {
      created = await execute<{ id: number; number: string }>('pos_refund', {
        sessionId, ticketId: ticket.id, method,
        lines: selected.map(line => ({ lineId: line.lineId, qty: line.qty })),
      });
      result = created;
      toast('common.success');
    } catch (cause) { error = formatError(cause); return; }
    finally { pending = false; }
    try { onrefunded?.(); } catch (cause) { error = formatError(cause); }
    await printCredit(created.id);
  }
</script>

<dialog bind:this={element} class="dialog wide" aria-labelledby={headingId} aria-busy={busy} oncancel={(event) => { if (busy) event.preventDefault(); }} onclose={() => open = false}>
  <header class="dialog-header"><h2 id={headingId}>{t('pos.refund')}</h2><button type="button" class="icon-button ghost" disabled={busy} title={t('common.close')} aria-label={t('common.close')} onclick={() => open = false}><X size={18} /></button></header>
  <form onsubmit={(event) => { event.preventDefault(); void refund(); }}>
    <div class="dialog-body">
      {#if loading}<p role="status">{t('common.loading')}</p>{/if}
      {#if error}<p class="alert error" role="alert">{error}</p>{/if}
      {#if result}
        <p class="alert success" role="status">{t('common.success')} · {t('documents.credit')} {result.number} · {t('common.reference')}: {result.id}</p>
        {#if printError}<p class="alert error" role="alert">{t('common.print')}: {printError}</p>{/if}
      {:else if ticket}
        <p>{t('pos.ticket')} {ticket.number} · {ticket.date} · {t('documents.totalTtc')}: {fixed(ticket.totalTtc)}</p>
        <label class="checkbox"><input type="checkbox" checked={allSelected} disabled={busy} onchange={(event) => { const checked = event.currentTarget.checked; selections = selections.map(line => ({ ...line, selected: checked })); }} />{t('common.all')}</label>
        <div class="table-wrap"><table>
          <thead><tr><th>{t('common.select')}</th><th>{t('documents.label')}</th><th class="numeric">{t('documents.qty')}</th><th>{t('pos.refundQuantity')}</th></tr></thead>
          <tbody>{#each selections as selection, index (selection.lineId)}
            {@const line = ticket.lines[index]}
            <tr><td><input type="checkbox" bind:checked={selection.selected} disabled={busy} aria-label={`${t('common.select')} ${line.name}`} /></td><td>{line.name}<br /><small>{line.sku}</small></td><td class="numeric">{fixed(line.qty, 3)} {line.unit}</td><td><QtyInput bind:value={selection.qty} min={1} max={line.qty} disabled={busy || !selection.selected} aria-label={`${t('pos.refundQuantity')} ${line.name}`} /></td></tr>
          {/each}</tbody>
        </table></div>
        <p>{t('common.selected', { count: selected.length })}</p>
        <label class="field">{t('documents.paymentMethod')}<select bind:value={method} disabled={busy}>{#each ['cash', 'card', 'transfer', 'cheque', 'other'] as item}<option value={item}>{t(`pos.${item}`)}</option>{/each}</select></label>
      {/if}
    </div>
    <footer class="dialog-footer">
      <button type="button" disabled={busy} onclick={() => open = false}>{t('common.close')}</button>
      {#if result}
        <button type="button" disabled={busy || !can('documents.view')} onclick={() => result && printCredit(result.id)}><Printer size={18} />{t('common.print')}</button>
      {:else if ticket}
        <button type="submit" disabled={busy || !selected.length || !can('pos.refund')}><RotateCcw size={18} />{t(pending ? 'common.saving' : 'pos.refundConfirm')}</button>
      {:else}
        <button type="button" disabled={busy || !can('pos.refund')} onclick={() => load(ticketId)}><RefreshCw size={18} />{t('common.retry')}</button>
      {/if}
    </footer>
  </form>
</dialog>