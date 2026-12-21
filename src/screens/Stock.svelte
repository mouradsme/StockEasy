<script lang="ts">
  import { money, quantity } from '../lib/format';
  import { onMount } from 'svelte';
  import { SlidersHorizontal, ChevronLeft, ChevronRight, Search, CircleCheck, TriangleAlert, PackageX } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { router } from '../lib/router.svelte';
  import StockAdjustDialog, { type StockProduct } from './StockAdjustDialog.svelte';
  import StockMovements from './StockMovements.svelte';
  import StockBatch from './parts/StockBatch.svelte';

  type Status = 'all' | 'ok' | 'low' | 'out' | 'attention';
  type Tone = 'success' | 'warning' | 'danger';
  interface Category { id: number; name: string }
  let tab = $state<'stock' | 'movements' | 'batch'>(router.params.tab === 'movements' ? 'movements' : router.params.tab === 'batch' && can('stock.adjust') ? 'batch' : 'stock');
  let rows = $state<StockProduct[]>([]);
  let categories = $state<Category[]>([]);
  let categoryId = $state<number | null>(null);
  let query = $state('');
  let status = $state<Status>(router.params.low === '1' ? 'attention' : 'all');
  let counts = $state({ ok: 0, low: 0, out: 0 });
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

  function toneOf(product: StockProduct): Tone { return product.stockQty <= 0 ? 'danger' : product.stockQty <= product.threshold ? 'warning' : 'success'; }
  function show(next: Status) { status = status === next ? 'all' : next; void load(true); }
  function pickCategory(id: number | null) { categoryId = id; void load(true); }

  async function load(reset = false) {
    if (reset) offset = 0;
    const request = ++generation;
    loading = true; error = '';
    try {
      if (!can('stock.view')) throw new Error('errors.denied');
      const [result, nextCategories] = await Promise.all([
        execute<{ rows: StockProduct[]; total: number; value: number; counts: { ok: number; low: number; out: number } }>('stock_list', { query, status, categoryId, offset, limit }),
        execute<Category[]>('list_categories'),
      ]);
      if (request !== generation) return;
      if (offset > 0 && offset >= result.total) { offset = Math.max(0, Math.floor((result.total - 1) / limit) * limit); await load(); return; }
      rows = result.rows; total = result.total; value = result.value; counts = result.counts; categories = nextCategories;
    } catch (cause) { if (request === generation) { rows = []; error = formatError(cause); } }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });
  async function adjusted() { notice = 'common.saved'; await load(); }
</script>

<div class="page">
  <header class="page-header"><div><h1>{t('stock.title')}</h1>{#if tab === 'stock'}<p class="muted subtitle">{t('stock.valueLine', { amount: money(value) })}</p>{/if}</div></header>
  <nav class="tabs big-tabs" aria-label={t('stock.title')}><button type="button" class:active={tab === 'stock'} aria-current={tab === 'stock' ? 'page' : undefined} onclick={() => { tab = 'stock'; void load(); }}>{t('stock.title')}</button><button type="button" class:active={tab === 'movements'} aria-current={tab === 'movements' ? 'page' : undefined} onclick={() => tab = 'movements'}>{t('stock.movements')}</button>{#if can('stock.adjust')}<button type="button" class:active={tab === 'batch'} aria-current={tab === 'batch' ? 'page' : undefined} onclick={() => tab = 'batch'}>{t('stock.batch')}</button>{/if}</nav>
  {#if tab === 'movements'}<div class="section"><StockMovements /></div>{:else if tab === 'batch'}<div class="section"><StockBatch /></div>{:else}
    <div class="tone-cards section">
      <button type="button" class="tone-card success" aria-pressed={status === 'ok'} onclick={() => show('ok')}><span class="tone-icon"><CircleCheck size={24} /></span><span class="tone-text"><span>{t('stock.cardOk')}</span><strong>{counts.ok}</strong><small>{t('stock.cardHint')}</small></span></button>
      <button type="button" class="tone-card warning" aria-pressed={status === 'low' || status === 'attention'} onclick={() => show('low')}><span class="tone-icon"><TriangleAlert size={24} /></span><span class="tone-text"><span>{t('stock.cardLow')}</span><strong>{counts.low}</strong><small>{t('stock.cardHint')}</small></span></button>
      <button type="button" class="tone-card danger" aria-pressed={status === 'out' || status === 'attention'} onclick={() => show('out')}><span class="tone-icon"><PackageX size={24} /></span><span class="tone-text"><span>{t('stock.cardOut')}</span><strong>{counts.out}</strong><small>{t('stock.cardHint')}</small></span></button>
    </div>
    <form class="toolbar" onsubmit={(event) => { event.preventDefault(); void load(true); }}>
      <div class="search-field grow"><Search size={18} /><input type="search" aria-label={t('stock.search')} placeholder={t('stock.search')} bind:value={query} oninput={() => void load(true)} /></div>
    </form>
    {#if categories.length}<div class="pill-row section" role="group" aria-label={t('products.category')}>
      <button type="button" class="pill" aria-pressed={categoryId === null} onclick={() => pickCategory(null)}>{t('stock.allCategories')}</button>
      {#each categories as category (category.id)}<button type="button" class="pill" aria-pressed={categoryId === category.id} onclick={() => pickCategory(category.id)}>{category.name}</button>{/each}
    </div>{/if}
    {#if status !== 'all'}<p class="filter-note section"><span class:text-success={status === 'ok'} class:text-warning={status === 'low' || status === 'attention'} class:text-danger={status === 'out'}>{t(`stock.only_${status}`)}</span><button type="button" class="small" onclick={() => show(status)}>{t('stock.showAll')}</button></p>{/if}
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}
    {#if notice}<p class="alert success" role="status">{t(notice)}</p>{/if}
    {#if loading && !rows.length}<p role="status">{t('common.loading')}</p>{:else if !error}
      <div class="table-wrap"><table class="stock-table"><thead><tr><th>{t('stock.product')}</th><th>{t('stock.inStock')}</th><th class="numeric">{t('stock.minStock')}</th><th class="numeric">{t('products.cost')}</th>{#if can('stock.adjust')}<th><span class="sr-only">{t('common.actions')}</span></th>{/if}</tr></thead><tbody>
        {#each rows as product (product.id)}{@const tone = toneOf(product)}<tr class="bar-{tone}" class:inactive={!product.active}>
          <td><strong class="name">{product.name}</strong><span class="sub-line">{[product.sku, product.categoryName, product.active ? null : t('common.inactive')].filter(Boolean).join(' · ')}</span></td>
          <td><span class="tone-pill {tone}">{#if tone === 'success'}<CircleCheck size={17} />{:else if tone === 'warning'}<TriangleAlert size={17} />{:else}<PackageX size={17} />{/if}<strong>{quantity(product.stockQty)}</strong> {product.unit}{#if tone !== 'success'}<span>· {t(tone === 'warning' ? 'stock.statusLow' : 'stock.statusOut')}</span>{/if}</span></td>
          <td class="numeric">{quantity(product.threshold)} {product.unit}{#if product.minStock <= 0}<span class="sub-line">{t('stock.generalMinimum')}</span>{/if}</td>
          <td class="numeric">{money(product.cost)}</td>
          {#if can('stock.adjust')}<td><div class="actions"><button type="button" class="row-action" aria-label={`${t('stock.adjust')} ${product.name}`} onclick={() => { selected = product; notice = ''; adjusting = true; }}><SlidersHorizontal size={17} />{t('stock.adjust')}</button></div></td>{/if}
        </tr>{:else}<tr><td colspan={can('stock.adjust') ? 5 : 4} class="empty-state">{t('stock.noProducts')}</td></tr>{/each}
      </tbody></table></div>
      <footer class="pagination"><span>{t('common.results', { count: total })}</span><div class="button-group"><button type="button" class="row-action" aria-label={t('common.previous')} disabled={offset === 0} onclick={() => { offset -= limit; void load(); }}><ChevronLeft size={18} />{t('common.previous')}</button><span>{t('common.pageOf', { page: Math.floor(offset / limit) + 1, total: Math.max(1, Math.ceil(total / limit)) })}</span><button type="button" class="row-action" aria-label={t('common.next')} disabled={offset + limit >= total} onclick={() => { offset += limit; void load(); }}>{t('common.next')}<ChevronRight size={18} /></button></div></footer>
    {/if}
  {/if}
</div>

<StockAdjustDialog bind:open={adjusting} productId={selected?.id} product={selected} ondone={adjusted} />

<style>
  .grow { flex: 1; }
  .name { font-size: 1.05rem; }
  .stock-table td { vertical-align: middle; }
  tr.inactive .name { color: var(--muted); }
  .actions { display: flex; justify-content: flex-end; }
  .small { min-height: calc(var(--control-height) - 6px); font-size: .9rem; }
  .text-success { color: var(--success); } .text-warning { color: var(--warning); } .text-danger { color: var(--danger); }
</style>
