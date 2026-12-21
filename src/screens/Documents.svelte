<script lang="ts">
  import DateInput from '../lib/ui/DateInput.svelte';
  import { date as formatDate, group } from '../lib/format';
  import { untrack } from 'svelte';
  import { Plus, Filter, RefreshCw, ChevronLeft, ChevronRight, FolderOpen } from 'lucide-svelte';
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
  function closeEditor() { editor = null; if (can('documents.view')) void load(offset); }
</script>

{#if editor}
  {#key editor.key}<DocumentEditor documentId={editor.id} kind={editor.kind} sourceDocumentId={editor.sourceDocumentId} onclose={closeEditor} ondeleted={closeEditor} />{/key}
{:else}
  <section class="page" aria-busy={pending}>
    <header class="page-header">
      <h1>{t(kind === 'receipt' ? 'documents.receipt' : 'documents.title')}</h1>
      <div class="button-group">
        {#if createKinds.length}
          <label class="field">{t('documents.kind')}<select bind:value={newKind} disabled={pending}>{#each createKinds as item}<option value={item}>{t(`documents.${item}`)}</option>{/each}</select></label>
          <button class="primary" disabled={pending} onclick={create}><Plus size={18} />{t('documents.new')}</button>
        {/if}
        {#if can('documents.view')}<button class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={pending} onclick={() => load(offset)}><RefreshCw size={18} /></button>{/if}
      </div>
    </header>
    {#if can('documents.view')}
      <form class="toolbar" onsubmit={(event) => { event.preventDefault(); void load(0, true); }}>
        <label class="field search">{t('documents.search')}<input type="search" bind:value={query} oninput={() => void load(0, true)} placeholder={t('documents.search')} /></label>
        <label class="field">{t('documents.kind')}<select bind:value={filterKind} disabled={pending} onchange={() => void load(0, true)}><option value="">{t('common.all')}</option>{#each kinds as item}<option value={item}>{t(`documents.${item}`)}</option>{/each}</select></label>
        <label class="field">{t('documents.status')}<select bind:value={status} disabled={pending} onchange={() => void load(0, true)}><option value="">{t('common.all')}</option>{#each ['draft', 'validated', 'cancelled'] as item}<option value={item}>{t(`documents.${item}`)}</option>{/each}</select></label>
        <label class="field">{t('common.from')}<DateInput bind:value={from} max={to || undefined} disabled={pending} onchange={() => void load(0, true)} /></label>
        <label class="field">{t('common.to')}<DateInput bind:value={to} min={from || undefined} disabled={pending} onchange={() => void load(0, true)} /></label>
      </form>
      {#if error}<p class="alert error" role="alert">{error}</p>{/if}
      {#if pending}<p role="status">{t('common.loading')}</p>{/if}
      <div class="summary-strip"><div class="summary-item">{t('common.count')}<strong>{total}</strong></div><div class="summary-item">{t('documents.totalTtc')}<strong>{group(fixed(sumTtc))}</strong></div></div>
      <div class="table-wrap"><table>
        <thead><tr><th>{t('documents.date')}</th><th>{t('documents.kind')}</th><th>{t('documents.number')}</th><th>{t('documents.customer')}</th><th>{t('documents.status')}</th><th class="numeric">{t('documents.totalTtc')}</th><th class="numeric">{t('documents.paid')}</th><th>{t('common.actions')}</th></tr></thead>
        <tbody>{#each rows as row (row.id)}<tr><td>{formatDate(row.date)}</td><td>{t(`documents.${row.kind}`)}</td><td>{row.number ?? `${t('documents.draft')} #${row.id}`}</td><td>{row.customerName ?? t('pos.walkIn')}</td><td><span class={`status ${row.status}`}>{t(`documents.${row.status}`)}</span></td><td class="numeric">{group(fixed(row.totalTtc))}</td><td class="numeric">{group(fixed(row.paid))}</td><td><button class="row-action" title={t('common.open')} aria-label={`${t('common.open')} ${row.number ?? row.id}`} disabled={pending} onclick={() => editor = { id: row.id, kind: row.kind, sourceDocumentId: row.sourceDocumentId, key: ++editorKey }}><FolderOpen size={18} />{t('common.open')}</button></td></tr>
        {:else}<tr><td colspan="8" class="empty-state">{t(pending ? 'common.loading' : 'documents.empty')}</td></tr>{/each}</tbody>
      </table></div>
      <footer class="pagination"><span>{t('common.results', { count: total })}</span><div class="button-group"><button class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={pending || offset === 0} onclick={() => load(Math.max(0, offset - limit))}><ChevronLeft size={18} />{t('common.previous')}</button><span>{t('common.pageOf', { page: Math.floor(offset / limit) + 1, total: Math.max(1, Math.ceil(total / limit)) })}</span><button class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={pending || offset + limit >= total} onclick={() => load(offset + limit)}>{t('common.next')}<ChevronRight size={18} /></button></div></footer>
    {:else if !createKinds.length}<p class="alert error" role="alert">{t('errors.denied')}</p>{/if}
  </section>
{/if}