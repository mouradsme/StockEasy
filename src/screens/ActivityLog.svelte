<script lang="ts">
  import DateInput from '../lib/ui/DateInput.svelte';
  import { date as formatDate } from '../lib/format';
  import { Filter, RefreshCw, ChevronLeft, ChevronRight } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';

  interface Entry { id: number; userId: number | null; displayName: string | null; action: string; entityType: string | null; entityId: number | null; details: string; createdAt: string }
  let from = $state('');
  let to = $state('');
  let userId = $state<number | undefined>();
  let rows = $state<Entry[]>([]);
  let total = $state(0);
  let offset = $state(0);
  let pending = $state(false);
  let error = $state('');
  const limit = 50;
  let revision = 0;
  let filters: Record<string, unknown> = {};

  async function load(nextOffset = 0, apply = false) {
    if (!can('journal.activity')) return;
    if (apply) filters = { from: from || null, to: to || null, userId: userId ?? null };
    const request = ++revision;
    pending = true;
    error = '';
    try {
      const result = await execute<{ rows: Entry[]; total: number }>('activity_log', { ...filters, limit, offset: nextOffset });
      if (request !== revision) return;
      rows = result.rows;
      total = result.total;
      offset = nextOffset;
    } catch (cause) { if (request === revision) error = formatError(cause); }
    finally { if (request === revision) pending = false; }
  }

  $effect(() => {
    if (can('journal.activity')) void load();
    return () => { revision++; };
  });
</script>

<section class="page" aria-busy={pending}>
  <header class="page-header">
    <h1>{t('journal.activity')}</h1>
    <button class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={pending || !can('journal.activity')} onclick={() => load(offset)}><RefreshCw size={18} /></button>
  </header>
  {#if !can('journal.activity')}
    <p class="alert error" role="alert">{t('errors.denied')}</p>
  {:else}
    <form class="toolbar" onsubmit={(event) => { event.preventDefault(); void load(0, true); }}>
      <label class="field">{t('common.from')}<DateInput bind:value={from} max={to || undefined} disabled={pending} onchange={() => void load(0, true)} /></label>
      <label class="field">{t('common.to')}<DateInput bind:value={to} min={from || undefined} disabled={pending} onchange={() => void load(0, true)} /></label>
      <label class="field">{t('journal.user')} ({t('common.reference')})<input type="number" min="1" step="1" bind:value={userId} disabled={pending} onchange={() => void load(0, true)} /></label>
    </form>
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}
    {#if pending}<p role="status">{t('common.loading')}</p>{/if}
    <div class="table-wrap">
      <table>
        <thead><tr><th>{t('journal.date')}</th><th>{t('journal.user')}</th><th>{t('journal.action')}</th><th>{t('journal.entity')}</th><th>{t('journal.details')}</th></tr></thead>
        <tbody>
          {#each rows as row (row.id)}
            <tr><td><time datetime={row.createdAt}>{formatDate(row.createdAt)}</time></td><td>{row.displayName ?? row.userId ?? t('common.none')}</td><td>{row.action}</td><td>{row.entityType ?? t('common.none')} {row.entityId ?? ''}</td><td class="details">{row.details}</td></tr>
          {:else}<tr><td colspan="5" class="empty-state">{t(pending ? 'common.loading' : 'journal.empty')}</td></tr>{/each}
        </tbody>
      </table>
    </div>
    <footer class="pagination">
      <span>{t('common.results', { count: total })}</span>
      <div class="button-group">
        <button class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={pending || offset === 0} onclick={() => load(Math.max(0, offset - limit))}><ChevronLeft size={18} />{t('common.previous')}</button>
        <span>{t('common.pageOf', { page: Math.floor(offset / limit) + 1, total: Math.max(1, Math.ceil(total / limit)) })}</span>
        <button class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={pending || offset + limit >= total} onclick={() => load(offset + limit)}>{t('common.next')}<ChevronRight size={18} /></button>
      </div>
    </footer>
  {/if}
</section>

<style>
  .details { max-width: 32rem; white-space: pre-wrap; overflow-wrap: anywhere; }
</style>