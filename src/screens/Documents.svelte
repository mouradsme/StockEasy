<script lang="ts">
  import DateInput from '../lib/ui/DateInput.svelte';
  import { date as formatDate, group } from '../lib/format';
  import { untrack } from 'svelte';
  import { Plus, RefreshCw, ChevronLeft, ChevronRight, Search, Files, Receipt, Truck, FileText, Undo2, PackagePlus, X } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { fixed as formatFixed } from '../lib/money';
  import { setting } from '../lib/settings.svelte';
  import type { DocumentKind } from '../lib/print';
  import DocumentEditor from './DocumentEditor.svelte';
  import { router } from '../lib/router.svelte';

  let { kind }: { kind?: DocumentKind } = $props();
  const icons = { ticket: Receipt, delivery: Truck, invoice: FileText, credit: Undo2, receipt: PackagePlus };
  function fixed(value: number) { return group(formatFixed(value, Number(setting('currency.decimals', '2')))); }
  interface Row { id: number; kind: DocumentKind; status: 'draft' | 'validated' | 'cancelled'; number: string | null; date: string; customerName: string | null; totalHt: number; totalTax: number; totalTtc: number; paid: number; sourceDocumentId: number | null }
  interface Editor { id: number | null; kind: DocumentKind; sourceDocumentId: number | null; key: number }
  const kinds: DocumentKind[] = ['ticket', 'delivery', 'invoice', 'credit', 'receipt'];
  const limit = 50;
  let query = $state('');
  let filterKind = $state('');
  let status = $state('');
  let from = $state('');
  let to = $state('');
  const dated = $derived(!!(query || status || from || to));
  let newKind = $state<DocumentKind>('invoice');
  let rows = $state<Row[]>([]);
  let total = $state(0);
  let sumTtc = $state(0);
  let offset = $state(0);
  let pending = $state(false);
  let error = $state('');
  let editor = $state<Editor | null>(null);
  let editorKey = 0;
  let revision = 0;
  let filters: Record<string, unknown> = {};
  const createKinds = $derived(kinds.filter(item => item !== 'ticket' && (item === 'receipt' ? can('stock.receive') : can('documents.create'))));

  async function load(nextOffset = 0, apply = false) {
    if (!can('documents.view')) return;
    if (apply) filters = { query, kind: filterKind || null, status: status || null, from: from || null, to: to || null };
    const request = ++revision;
    pending = true; error = '';
    try {
      const result = await execute<{ rows: Row[]; total: number; sumTtc: number }>('list_documents', { ...filters, limit, offset: nextOffset });
      if (request !== revision) return;
      if (result.total > 0 && nextOffset >= result.total) { await load(Math.floor((result.total - 1) / limit) * limit); return; }
      rows = result.rows; total = result.total; sumTtc = result.sumTtc; offset = result.total ? nextOffset : 0;
    } catch (cause) { if (request === revision) error = formatError(cause); }
    finally { if (request === revision) pending = false; }
  }

  $effect(() => {
    const selectedKind = kind;
    const allowed = can('documents.view');
    untrack(() => {
      filterKind = selectedKind ?? '';
      newKind = selectedKind && createKinds.includes(selectedKind) ? selectedKind : createKinds[0] ?? 'invoice';
      filters = { kind: selectedKind ?? null };
      if (allowed) void load();
    });
    return () => { revision++; };
  });

  $effect(() => {
    const id = Number(router.params.id);
    const target = router.params.kind as DocumentKind;
    if (Number.isSafeInteger(id) && id > 0 && kinds.includes(target)) untrack(() => { editor = { id, kind: target, sourceDocumentId: null, key: ++editorKey }; });
  });

  function create() {
    const selectedKind = createKinds.includes(newKind) ? newKind : createKinds[0];
    if (!selectedKind || pending) return;
    editor = { id: null, kind: selectedKind, sourceDocumentId: null, key: ++editorKey };
  }
  function open(row: Row) { if (!pending) editor = { id: row.id, kind: row.kind, sourceDocumentId: row.sourceDocumentId, key: ++editorKey }; }
  function pickKind(next: string) { filterKind = next; if (createKinds.includes(next as DocumentKind)) newKind = next as DocumentKind; void load(0, true); }
  function reset() { query = ''; status = ''; from = ''; to = ''; void load(0, true); }
  const due = (row: Row) => row.status === 'validated' && row.kind !== 'receipt' ? Math.max(0, row.totalTtc - row.paid) : null;
  function closeEditor() { editor = null; if (can('documents.view')) void load(offset); }
</script>

{#if editor}
  {#key editor.key}<DocumentEditor documentId={editor.id} kind={editor.kind} sourceDocumentId={editor.sourceDocumentId} onclose={closeEditor} ondeleted={closeEditor} />{/key}
{:else}
  <section class="page" aria-busy={pending}>
    <header class="page-header">
      <h1>{t(kind === 'receipt' ? 'documents.receipt' : 'documents.title')}</h1>
      <div class="header-actions">
        {#if can('documents.view')}<button class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={pending} onclick={() => load(offset)}><RefreshCw size={18} /></button>{/if}
        {#if createKinds.length}
          <div class="new-document">
            <select aria-label={t('documents.kind')} bind:value={newKind} disabled={pending}>{#each createKinds as item}<option value={item}>{t(`documents.${item}`)}</option>{/each}</select>
            <button class="primary" disabled={pending} onclick={create}><Plus size={18} />{t('documents.new')}</button>
          </div>
        {/if}
      </div>
    </header>
    {#if can('documents.view')}
      <div class="kind-tabs" role="group" aria-label={t('documents.kind')}>
        <button type="button" class="pill" aria-pressed={filterKind === ''} onclick={() => pickKind('')}><Files size={17} />{t('common.all')}</button>
        {#each kinds as item}{@const Icon = icons[item]}<button type="button" class="pill" aria-pressed={filterKind === item} onclick={() => pickKind(item)}><Icon size={17} />{t(`documents.${item}`)}</button>{/each}
      </div>
      <div class="card list-card">
        <form class="filters" onsubmit={(event) => { event.preventDefault(); void load(0, true); }}>
          <div class="search-field"><Search size={18} /><input type="search" aria-label={t('documents.search')} placeholder={t('documents.search')} bind:value={query} oninput={() => void load(0, true)} /></div>
          <div class="segmented" role="group" aria-label={t('documents.status')}>
            {#each ['', 'draft', 'validated', 'cancelled'] as item}<button type="button" aria-pressed={status === item} onclick={() => { status = item; void load(0, true); }}>{t(item ? `documents.${item}` : 'common.all')}</button>{/each}
          </div>
          <label class="range">{t('common.from')}<DateInput bind:value={from} max={to || undefined} onchange={() => void load(0, true)} /></label>
          <label class="range">{t('common.to')}<DateInput bind:value={to} min={from || undefined} onchange={() => void load(0, true)} /></label>
          {#if dated}<button type="button" class="icon-button ghost" title={t('documents.clearFilters')} aria-label={t('documents.clearFilters')} onclick={reset}><X size={18} /></button>{/if}
        </form>
        <div class="totals-line" aria-live="polite">
          <span>{t('common.results', { count: total })}</span>
          <span>{t('documents.totalTtc')} <strong>{fixed(sumTtc)}</strong></span>
        </div>
        {#if error}<p class="alert error" role="alert">{error}</p>{/if}
        <div class="table-wrap"><table class="documents">
          <thead><tr><th>{t('documents.number')}</th><th>{t('documents.customer')}</th><th>{t('documents.date')}</th><th>{t('documents.status')}</th><th class="numeric">{t('documents.totalTtc')}</th><th class="numeric">{t('documents.due')}</th></tr></thead>
          <tbody>{#each rows as row (row.id)}{@const Icon = icons[row.kind]}{@const rest = due(row)}
            <tr class:cancelled={row.status === 'cancelled'} onclick={() => open(row)}>
              <td><button type="button" class="doc-link" disabled={pending} aria-label={`${t('common.open')} ${row.number ?? row.id}`} onclick={(event) => { event.stopPropagation(); open(row); }}>
                <span class="kind-icon {row.kind}"><Icon size={18} /></span>
                <span class="doc-name"><strong>{row.number ?? `${t('documents.draft')} #${row.id}`}</strong><small>{t(`documents.${row.kind}`)}</small></span>
              </button></td>
              <td>{row.customerName ?? t('pos.walkIn')}</td>
              <td class="nowrap">{formatDate(row.date)}</td>
              <td><span class={`status ${row.status}`}>{t(`documents.${row.status}`)}</span></td>
              <td class="numeric"><strong>{fixed(row.totalTtc)}</strong></td>
              <td class="numeric">{#if rest === null}<span class="muted">—</span>{:else if rest === 0}<span class="badge success">{t('documents.paid')}</span>{:else}<span class="badge {row.paid > 0 ? 'warning' : 'danger'}">{fixed(rest)}</span>{/if}</td>
            </tr>
          {:else}<tr><td colspan="6" class="empty-state"><Files size={32} /><p>{t(pending ? 'common.loading' : 'documents.empty')}</p></td></tr>{/each}</tbody>
        </table></div>
        {#if total > limit}<footer class="pagination"><span>{t('common.pageOf', { page: Math.floor(offset / limit) + 1, total: Math.max(1, Math.ceil(total / limit)) })}</span><div class="button-group"><button class="row-action" disabled={pending || offset === 0} onclick={() => load(Math.max(0, offset - limit))}><ChevronLeft size={18} />{t('common.previous')}</button><button class="row-action" disabled={pending || offset + limit >= total} onclick={() => load(offset + limit)}>{t('common.next')}<ChevronRight size={18} /></button></div></footer>{/if}
      </div>
    {:else if !createKinds.length}<p class="alert error" role="alert">{t('errors.denied')}</p>{/if}
  </section>
{/if}

<style>
  .header-actions, .new-document { display: flex; align-items: center; gap: .5rem; }
  .new-document select { width: auto; }
  .kind-tabs { display: flex; flex-wrap: wrap; gap: .5rem; margin-bottom: 1rem; }
  .kind-tabs .pill { display: inline-flex; align-items: center; gap: .4rem; }
  .list-card { padding: .85rem 1rem 1rem; }
  .filters { display: flex; flex-wrap: wrap; align-items: center; gap: .65rem; }
  .filters .search-field { flex: 1; min-width: 220px; }
  .range { display: flex; align-items: center; gap: .4rem; color: var(--muted); font-size: .86rem; }
  .totals-line { display: flex; justify-content: space-between; gap: 1rem; flex-wrap: wrap; padding: .75rem .25rem .5rem; color: var(--muted); }
  .totals-line strong { color: var(--text); font-size: 1.15rem; margin-inline-start: .35rem; }
  .documents tbody tr { cursor: pointer; }
  .documents tbody tr:hover { background: var(--surface-alt); }
  .documents tr.cancelled td:not(:nth-child(4)) { opacity: .6; }
  .doc-link { display: flex; align-items: center; gap: .7rem; border: 0; background: none; box-shadow: none; padding: 0; min-height: 0; text-align: start; }
  .doc-link:hover:not(:disabled) { background: none; }
  .doc-name { display: grid; }
  .doc-name small { color: var(--muted); font-weight: 500; }
  .kind-icon { display: grid; place-items: center; width: 36px; height: 36px; flex-shrink: 0; border-radius: var(--radius); background: var(--primary-soft); color: var(--primary); }
  .kind-icon.credit { background: var(--danger-soft); color: var(--danger); }
  .kind-icon.receipt { background: var(--success-soft); color: var(--success); }
  .nowrap { white-space: nowrap; }
</style>
