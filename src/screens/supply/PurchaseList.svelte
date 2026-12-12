<script lang="ts">
  import { onMount } from 'svelte';
  import { FolderOpen, ChevronLeft, ChevronRight, Search } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { errorMessage } from '../../lib/errors';
  import { t } from '../../lib/i18n.svelte';
  import { date, money } from '../../lib/format';
  import { statusTone, type PurchaseRow } from './types';
  let { onopen, revision = 0, supplierId = null, compact = false }: { onopen: (id: number) => void; revision?: number; supplierId?: number | null; compact?: boolean } = $props();
  type Filter = 'open' | 'unpaid' | 'all';
  let filter = $state<Filter>('all');
  let query = $state('');
  let rows = $state<PurchaseRow[]>([]);
  let total = $state(0);
  let counts = $state({ open: 0, unpaid: 0, owed: 0 });
  let offset = $state(0);
  const limit = 25;
  let loading = $state(true);
  let error = $state('');
  let generation = 0;
  async function load(reset = false) {
    if (reset) offset = 0;
    const request = ++generation; loading = true; error = '';
    try {
      const result = await execute<{ rows: PurchaseRow[]; total: number; open: number; unpaid: number; owed: number }>('list_purchases', { query, offset, limit, supplierId, status: filter === 'all' ? null : filter });
      if (request !== generation) return;
      rows = result.rows; total = result.total; counts = { open: result.open, unpaid: result.unpaid, owed: result.owed };
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => () => { generation++; });
  $effect(() => { void revision; void load(); });
  function choose(next: Filter) { filter = next; void load(true); }
</script>

{#if !compact}
  <div class="toolbar">
    <div class="segmented" role="radiogroup" aria-label={t('supply.show')}>
      <button role="radio" aria-checked={filter === 'all'} onclick={() => choose('all')}>{t('supply.filterAll')}</button>
      <button role="radio" aria-checked={filter === 'open'} onclick={() => choose('open')}>{t('supply.filterOpen')}{#if counts.open}<span class="badge warning">{counts.open}</span>{/if}</button>
      <button role="radio" aria-checked={filter === 'unpaid'} onclick={() => choose('unpaid')}>{t('supply.filterUnpaid')}{#if counts.unpaid}<span class="badge danger">{counts.unpaid}</span>{/if}</button>
    </div>
    <label class="search-field search"><Search size={18} /><input aria-label={t('supply.searchPurchases')} placeholder={t('supply.searchPurchases')} bind:value={query} oninput={() => void load(true)} /></label>
  </div>
  {#if counts.owed > 0}<p class="alert warning owed-banner">{t('supply.totalOwedSuppliers', { amount: money(counts.owed) })}</p>{/if}
{/if}
{#if error}<p class="alert error" role="alert">{error}</p>{/if}
{#if loading && !rows.length}<p role="status">{t('common.loading')}</p>{:else if !error}
  <div class="table-wrap"><table>
    <thead><tr><th>{t('supply.date')}</th><th>{t('supply.number')}</th>{#if supplierId === null}<th>{t('supply.supplier')}</th>{/if}<th>{t('supply.status')}</th><th class="numeric">{t('supply.total')}</th><th class="numeric">{t('supply.stillOwed')}</th><th><span class="sr-only">{t('common.actions')}</span></th></tr></thead>
    <tbody>
      {#each rows as row (row.id)}
        {@const owed = row.status === 'received' ? row.total - row.paid : 0}
        <tr class="clickable" onclick={() => onopen(row.id)}>
          <td>{date(row.date)}</td>
          <td>{row.number ?? t('supply.notNumbered')}</td>
          {#if supplierId === null}<td><strong>{row.supplierName}</strong></td>{/if}
          <td><span class="badge {statusTone[row.status]}">{t(`supply.status_${row.status}`)}</span></td>
          <td class="numeric">{money(row.total)}</td>
          <td class="numeric">{#if owed > 0}<strong class="owing">{money(owed)}</strong>{:else}<span class="muted">—</span>{/if}</td>
          <td><button onclick={event => { event.stopPropagation(); onopen(row.id); }}><FolderOpen size={17} />{t('supply.open')}</button></td>
        </tr>
      {:else}<tr><td colspan={supplierId === null ? 7 : 6} class="empty-state">{t('supply.noPurchases')}</td></tr>{/each}
    </tbody>
  </table></div>
  {#if total > limit}
    <footer class="pagination"><span>{t('common.results', { count: total })}</span><div class="button-group">
      <button disabled={offset === 0} onclick={() => { offset -= limit; void load(); }}><ChevronLeft size={18} />{t('common.previous')}</button>
      <button disabled={offset + limit >= total} onclick={() => { offset += limit; void load(); }}>{t('common.next')}<ChevronRight size={18} /></button>
    </div></footer>
  {/if}
{/if}

<style>
  .segmented .badge { margin-inline-start: .4rem; }
  .owed-banner { margin-bottom: 1rem; }
  .owing { color: var(--warning); }
  tr.clickable { cursor: pointer; }
  tr.clickable:hover td { background: var(--surface-alt); }
</style>
