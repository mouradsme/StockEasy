<script lang="ts">
  import { onMount } from 'svelte';
  import { SlidersHorizontal, RefreshCw, ChevronLeft, ChevronRight } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { router } from '../lib/router.svelte';
  import { loadSettings, setting } from '../lib/settings.svelte';
  import { fixed } from '../lib/money';
  import StockAdjustDialog, { type StockProduct } from './StockAdjustDialog.svelte';
  import StockMovements from './StockMovements.svelte';

  let tab = $state<'stock' | 'movements'>('stock');
  let rows = $state<StockProduct[]>([]);
  let query = $state('');
  let lowOnly = $state(router.params.low === '1');
  let total = $state(0);
  let value = $state(0);
  let offset = $state(0);
  const limit = 25;
  let loading = $state(false);
  let error = $state('');
  let notice = $state('');
  let adjusting = $state(false);
  let selected = $state<StockProduct | undefined>();
  let generation = 0;
  function money(amount: number) { return `${fixed(amount, Number(setting('currency.decimals', '2')))} ${setting('currency.symbol')}`; }

  async function load(reset = false) {
    if (reset) offset = 0;
    const request = ++generation;
    loading = true; error = '';
    try {
      if (!can('stock.view')) throw new Error('errors.denied');
      const [result] = await Promise.all([
        execute<{ rows: StockProduct[]; total: number; value: number }>('stock_list', { query, lowOnly, offset, limit }),
        loadSettings(),
      ]);
      if (request !== generation) return;
      if (offset > 0 && offset >= result.total) { offset = Math.max(0, Math.floor((result.total - 1) / limit) * limit); await load(); return; }
      rows = result.rows; total = result.total; value = result.value;
    } catch (cause) { if (request === generation) { rows = []; error = formatError(cause); } }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });
  async function adjusted() { notice = 'common.saved'; await load(); }
</script>

<div class="page">
  <header class="page-header"><h1>{t('stock.title')}</h1>{#if tab === 'stock'}<button type="button" class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading || adjusting} onclick={() => void load()}><RefreshCw size={18} /></button>{/if}</header>
  <nav class="tabs" aria-label={t('stock.title')}><button type="button" class:active={tab === 'stock'} aria-pressed={tab === 'stock'} onclick={() => { tab = 'stock'; void load(); }}>{t('stock.title')}</button><button type="button" class:active={tab === 'movements'} aria-pressed={tab === 'movements'} onclick={() => tab = 'movements'}>{t('stock.movements')}</button></nav>
  {#if tab === 'movements'}<div class="section"><StockMovements /></div>{:else}
    <form class="toolbar section" onsubmit={(event) => { event.preventDefault(); void load(true); }}>
      <label class="field search">{t('stock.search')}<input type="search" bind:value={query} placeholder={t('stock.search')} oninput={() => void load(true)} /></label>
      <label class="checkbox"><input type="checkbox" bind:checked={lowOnly} onchange={() => void load(true)} />{t('stock.lowOnly')}</label>
      <button type="submit" disabled={loading}><SlidersHorizontal size={18} />{t('common.filter')}</button>
    </form>
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}
    {#if notice}<p class="alert success" role="status">{t(notice)}</p>{/if}
    {#if loading}<p role="status">{t('common.loading')}</p>{:else if !error}
      <div class="summary-strip"><div class="summary-item">{t('stock.value')}<strong>{money(value)}</strong></div><div class="summary-item">{t('products.title')}<strong>{total}</strong></div></div>
      <div class="table-wrap"><table><thead><tr><th>{t('products.sku')}</th><th>{t('stock.product')}</th><th>{t('common.unit')}</th><th class="numeric">{t('products.cost')}</th><th class="numeric">{t('stock.quantity')}</th><th class="numeric">{t('stock.minStock')}</th><th>{t('common.status')}</th>{#if can('stock.adjust')}<th>{t('common.actions')}</th>{/if}</tr></thead><tbody>
        {#each rows as product (product.id)}<tr><td>{product.sku}</td><td><strong>{product.name}</strong></td><td>{product.unit}</td><td class="numeric">{money(product.cost)}</td><td class="numeric">{fixed(product.stockQty, 3)}</td><td class="numeric">{product.minStock > 0 ? fixed(product.minStock, 3) : `${fixed(product.threshold, 3)} *`}</td><td>{#if product.stockQty <= product.threshold}<span class="badge warning">{t('stock.lowOnly')}</span>{:else}{t('common.none')}{/if}</td>{#if can('stock.adjust')}<td><button type="button" class="icon-button" title={t('stock.adjust')} aria-label={`${t('stock.adjust')} ${product.name}`} onclick={() => { selected = product; notice = ''; adjusting = true; }}><SlidersHorizontal size={18} /></button></td>{/if}</tr>{:else}<tr><td colspan={can('stock.adjust') ? 8 : 7} class="empty-state">{t('common.empty')}</td></tr>{/each}
      </tbody></table></div>
      <footer class="pagination"><span>{t('common.results', { count: total })}</span><div class="button-group"><button type="button" class="icon-button" title={t('common.previous')} aria-label={t('common.previous')} disabled={offset === 0} onclick={() => { offset -= limit; void load(); }}><ChevronLeft size={18} /></button><span>{t('common.pageOf', { page: Math.floor(offset / limit) + 1, total: Math.max(1, Math.ceil(total / limit)) })}</span><button type="button" class="icon-button" title={t('common.next')} aria-label={t('common.next')} disabled={offset + limit >= total} onclick={() => { offset += limit; void load(); }}><ChevronRight size={18} /></button></div></footer>
    {/if}
  {/if}
</div>

<StockAdjustDialog bind:open={adjusting} productId={selected?.id} product={selected} ondone={adjusted} />