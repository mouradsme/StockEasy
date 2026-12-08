<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus, Pencil, RefreshCw, ChevronLeft, ChevronRight } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import CustomerEditor, { type Customer } from './CustomerEditor.svelte';
  import type { PriceLevel } from './ProductEditor.svelte';
  let rows = $state<Customer[]>([]);
  let levels = $state<PriceLevel[]>([]);
  let query = $state('');
  let offset = $state(0);
  let total = $state(0);
  const limit = 25;
  let loading = $state(true);
  let error = $state('');
  let notice = $state(false);
  let editing = $state(false);
  let selected = $state<number | null>(null);
  let generation = 0;
  async function load(reset = false) {
    if (reset) offset = 0;
    const request = ++generation; loading = true; error = '';
    try {
      const [result, nextLevels] = await Promise.all([execute<{ rows: Customer[]; total: number }>('list_customers', { query, offset, limit }), execute<PriceLevel[]>('list_price_levels')]);
      if (request !== generation) return;
      if (offset > 0 && offset >= result.total) { offset = Math.max(0, Math.floor((result.total - 1) / limit) * limit); await load(); return; }
      rows = result.rows; total = result.total; levels = nextLevels;
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });
  function edit(id: number | null) { selected = id; editing = true; notice = false; }
</script>

<div class="page">
  <header class="page-header"><h1>{t('customers.title')}</h1>{#if !editing && can('customers.edit')}<button class="primary" onclick={() => edit(null)}><Plus size={18} />{t('customers.new')}</button>{/if}</header>
  {#if editing}{#key selected}<CustomerEditor id={selected} onclose={() => editing = false} onsaved={() => { editing = false; notice = true; void load(); }} />{/key}{:else}
    <form class="toolbar" onsubmit={(event) => { event.preventDefault(); void load(true); }}><input class="search" aria-label={t('customers.search')} placeholder={t('customers.search')} bind:value={query} oninput={() => void load(true)} /><button type="button" class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading} onclick={() => void load()}><RefreshCw size={18} /></button></form>
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if notice}<p class="alert success" role="status">{t('common.saved')}</p>{/if}
    {#if loading}<p role="status">{t('common.loading')}</p>{:else if !error}<div class="table-wrap"><table><thead><tr><th>{t('customers.name')}</th><th>{t('customers.phone')}</th><th>{t('customers.email')}</th><th>{t('customers.priceLevel')}</th><th>{t('common.status')}</th><th>{t('common.actions')}</th></tr></thead><tbody>{#each rows as row (row.id)}<tr><td><strong>{row.name}</strong></td><td>{row.phone}</td><td>{row.email}</td><td>{levels.find(level => level.id === row.priceLevelId)?.name ?? t('products.defaultPrice')}</td><td><span class="badge" class:success={row.active}>{t(row.active ? 'common.active' : 'common.inactive')}</span></td><td><div class="actions">{#if can('customers.edit')}<button class="icon-button" title={t('common.edit')} aria-label={`${t('common.edit')} ${row.name}`} onclick={() => edit(row.id)}><Pencil size={16} /></button>{/if}</div></td></tr>{:else}<tr><td colspan="6" class="empty-state">{t('customers.empty')}</td></tr>{/each}</tbody></table></div>
      <footer class="pagination"><span>{t('common.results', { count: total })}</span><div class="button-group"><button class="icon-button" title={t('common.previous')} aria-label={t('common.previous')} disabled={offset === 0} onclick={() => { offset -= limit; void load(); }}><ChevronLeft size={18} /></button><span>{t('common.pageOf', { page: Math.floor(offset / limit) + 1, total: Math.max(1, Math.ceil(total / limit)) })}</span><button class="icon-button" title={t('common.next')} aria-label={t('common.next')} disabled={offset + limit >= total} onclick={() => { offset += limit; void load(); }}><ChevronRight size={18} /></button></div></footer>
    {/if}
  {/if}
</div>