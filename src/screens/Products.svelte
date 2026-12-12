<script lang="ts">
  import { group, quantity } from '../lib/format';
  import { onMount } from 'svelte';
  import { Plus, Pencil, Trash2, RefreshCw, ChevronLeft, ChevronRight } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { fixed } from '../lib/money';
  import Dialog from '../lib/ui/Dialog.svelte';
  import ProductEditor, { type Product, type Category, type PriceLevel } from './ProductEditor.svelte';
  import Categories from './Categories.svelte';
  import PriceLevels from './PriceLevels.svelte';

  let tab = $state('products');
  let rows = $state<Product[]>([]);
  let categories = $state<Category[]>([]);
  let levels = $state<PriceLevel[]>([]);
  let query = $state('');
  let categoryId = $state<number | null>(null);
  let includeInactive = $state(false);
  let offset = $state(0);
  const limit = 25;
  let total = $state(0);
  let decimals = $state(2);
  let currency = $state('');
  let loading = $state(true);
  let pending = $state(false);
  let error = $state('');
  let notice = $state('');
  let editing = $state(false);
  let selected = $state<number | null>(null);
  let generation = 0;
  async function load(reset = false) {
    if (reset) offset = 0;
    const request = ++generation;
    loading = true; error = '';
    try {
      const [result, nextCategories, nextLevels, settings] = await Promise.all([
        execute<{ rows: Product[]; total: number }>('search_products', { query, categoryId, includeInactive, offset, limit }),
        execute<Category[]>('list_categories'), execute<PriceLevel[]>('list_price_levels'), execute<Record<string, string>>('get_settings')
      ]);
      if (request !== generation) return;
      if (offset > 0 && offset >= result.total) { offset = Math.max(0, Math.floor((result.total - 1) / limit) * limit); await load(); return; }
      rows = result.rows; total = result.total; categories = nextCategories; levels = nextLevels;
      decimals = Number(settings['currency.decimals'] ?? '2'); currency = settings['currency.symbol'] ?? '';
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });
  function edit(id: number | null) { selected = id; editing = true; notice = ''; }
  async function remove(product: Product) {
    if (pending || !can('products.delete') || !window.confirm(t('products.deleteConfirm'))) return;
    pending = true; error = ''; notice = '';
    try { const result = await execute<{ archived?: boolean }>('delete_product', { id: product.id }); notice = result.archived ? 'products.archived' : 'common.deleted'; await load(); }
    catch (cause) { error = errorMessage(cause); }
    finally { pending = false; }
  }
  function switchTab(value: string) { tab = value; if (value === 'products') void load(); }
</script>

<div class="page">
  <header class="page-header"><h1>{t('products.title')}</h1>{#if tab === 'products' && can('products.edit')}<button class="primary" disabled={pending} onclick={() => edit(null)}><Plus size={18} />{t('products.new')}</button>{/if}</header>
  <Dialog bind:open={editing} wide title={t(selected === null ? 'products.new' : 'products.edit')}>{#if editing}{#key selected}<ProductEditor embedded id={selected} onclose={() => editing = false} onsaved={() => { editing = false; notice = 'common.saved'; void load(); }} />{/key}{/if}</Dialog>
    <nav class="tabs" aria-label={t('products.title')}><button aria-pressed={tab === 'products'} class:active={tab === 'products'} disabled={pending} onclick={() => switchTab('products')}>{t('products.title')}</button><button aria-pressed={tab === 'categories'} class:active={tab === 'categories'} disabled={pending} onclick={() => switchTab('categories')}>{t('products.categories')}</button><button aria-pressed={tab === 'levels'} class:active={tab === 'levels'} disabled={pending} onclick={() => switchTab('levels')}>{t('products.priceLevels')}</button></nav>
    {#if tab === 'categories'}<Categories />{:else if tab === 'levels'}<PriceLevels />{:else}
      <form class="toolbar section" onsubmit={(event) => { event.preventDefault(); void load(true); }}>
        <input class="search" aria-label={t('products.search')} placeholder={t('products.search')} bind:value={query} oninput={() => void load(true)} />
        <select aria-label={t('products.category')} bind:value={categoryId} onchange={() => void load(true)}><option value={null}>{t('common.all')}</option>{#each categories as category}<option value={category.id}>{category.name}</option>{/each}</select>
        <label class="checkbox"><input type="checkbox" bind:checked={includeInactive} onchange={() => void load(true)} />{t('common.inactive')}</label>
        <button type="button" class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading || pending} onclick={() => void load()}><RefreshCw size={18} /></button>
      </form>
      {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if notice}<p class="alert success" role="status">{t(notice)}</p>{/if}
      {#if loading}<p role="status">{t('common.loading')}</p>{:else if !error}
        <div class="table-wrap"><table><thead><tr><th>{t('products.sku')}</th><th>{t('products.name')}</th><th>{t('products.category')}</th><th class="numeric">{t('products.price')}</th><th class="numeric">{t('products.stock')}</th><th>{t('common.status')}</th><th>{t('common.actions')}</th></tr></thead><tbody>
          {#each rows as product (product.id)}<tr><td>{product.sku}</td><td><strong>{product.name}</strong><div class="field-help">{product.unit}</div></td><td>{categories.find(category => category.id === product.categoryId)?.name ?? t('common.none')}</td><td class="numeric">{#if product.prices.find(price => price.priceLevelId === levels.find(level => level.isDefault)?.id)}{group(fixed(product.prices.find(price => price.priceLevelId === levels.find(level => level.isDefault)?.id)!.price, decimals))} {currency}{:else}{t('common.none')}{/if}</td><td class="numeric"><span class:field-error={product.stockQty <= product.minStock}>{quantity(product.stockQty)}</span></td><td><span class="badge" class:success={product.active}>{t(product.active ? 'common.active' : 'common.inactive')}</span></td><td><div class="actions">{#if can('products.edit')}<button class="row-action" title={t('common.edit')} aria-label={`${t('common.edit')} ${product.name}`} disabled={pending} onclick={() => edit(product.id)}><Pencil size={16} />{t('common.edit')}</button>{/if}{#if can('products.delete')}<button class="row-action danger-action danger" title={t('common.delete')} aria-label={`${t('common.delete')} ${product.name}`} disabled={pending} onclick={() => void remove(product)}><Trash2 size={16} />{t('common.delete')}</button>{/if}</div></td></tr>{:else}<tr><td colspan="7" class="empty-state">{t('products.empty')}</td></tr>{/each}
        </tbody></table></div>
        <footer class="pagination"><span>{t('common.results', { count: total })}</span><div class="button-group"><button class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={offset === 0 || pending} onclick={() => { offset -= limit; void load(); }}><ChevronLeft size={18} />{t('common.previous')}</button><span>{t('common.pageOf', { page: Math.floor(offset / limit) + 1, total: Math.max(1, Math.ceil(total / limit)) })}</span><button class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={offset + limit >= total || pending} onclick={() => { offset += limit; void load(); }}>{t('common.next')}<ChevronRight size={18} /></button></div></footer>
      {/if}
    {/if}
</div>