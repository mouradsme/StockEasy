<script lang="ts">
  import { date as formatDate, quantity } from '../lib/format';
  import { onMount } from 'svelte';
  import { RefreshCw, ChevronLeft, ChevronRight, Search } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t, hasTranslation } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { fixed } from '../lib/money';

  interface ProductOption { id: number; sku: string; name: string }
  interface Movement { id: number; productId: number; sku: string; name: string; documentId: number | null; kind: string; qty: number; reason: string; userId: number; createdAt: string }
  let rows = $state<Movement[]>([]);
  let total = $state(0);
  let offset = $state(0);
  const limit = 25;
  let productId = $state<number | null>(null);
  let selectedProduct = $state<ProductOption | null>(null);
  let products = $state<ProductOption[]>([]);
  let query = $state('');
  let productOffset = $state(0);
  let productTotal = $state(0);
  let productsLoading = $state(false);
  let productsError = $state('');
  let from = $state('');
  let to = $state('');
  let loading = $state(false);
  let error = $state('');
  let generation = 0;
  let productGeneration = 0;

  async function loadProducts(reset = false) {
    if (reset) productOffset = 0;
    const request = ++productGeneration;
    productsLoading = true; productsError = '';
    try {
      if (!can('stock.view')) throw new Error('errors.denied');
      const result = await execute<{ rows: ProductOption[]; total: number }>('search_products', { query, includeInactive: true, categoryId: null, offset: productOffset, limit });
      if (request !== productGeneration) return;
      if (productOffset > 0 && productOffset >= result.total) { productOffset = Math.max(0, Math.floor((result.total - 1) / limit) * limit); await loadProducts(); return; }
      products = result.rows; productTotal = result.total;
    } catch (cause) { if (request === productGeneration) { products = []; productsError = formatError(cause); } }
    finally { if (request === productGeneration) productsLoading = false; }
  }
  async function load(reset = false) {
    if (reset) offset = 0;
    const request = ++generation;
    loading = true; error = '';
    try {
      if (!can('stock.view')) throw new Error('errors.denied');
      if (from && to && from > to) throw new Error('errors.invalidDate');
      const result = await execute<{ rows: Movement[]; total: number }>('stock_movements', { productId, from: from || null, to: to || null, offset, limit });
      if (request !== generation) return;
      if (offset > 0 && offset >= result.total) { offset = Math.max(0, Math.floor((result.total - 1) / limit) * limit); await load(); return; }
      rows = result.rows; total = result.total;
    } catch (cause) { if (request === generation) { rows = []; error = formatError(cause); } }
    finally { if (request === generation) loading = false; }
  }
  function choose() {
    selectedProduct = products.find(item => item.id === productId) ?? (selectedProduct?.id === productId ? selectedProduct : null);
    void load(true);
  }
  onMount(() => { void load(); void loadProducts(); return () => { generation++; productGeneration++; }; });
</script>

<section aria-label={t('stock.movements')}>
  <header class="page-header"><h2>{t('stock.movements')}</h2><button type="button" class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading || productsLoading} onclick={() => { void load(); void loadProducts(); }}><RefreshCw size={18} /></button></header>
  <fieldset><legend>{t('stock.product')}</legend>
    <form class="toolbar" onsubmit={(event) => { event.preventDefault(); void loadProducts(true); }}>
      <label class="field search">{t('stock.search')}<input type="search" bind:value={query} placeholder={t('stock.search')} oninput={() => void loadProducts(true)} /></label>
      <button type="submit" class="icon-button" title={t('common.search')} aria-label={t('common.search')} disabled={productsLoading}><Search size={18} /></button>
      <label class="field search">{t('stock.product')}<select bind:value={productId} disabled={productsLoading} onchange={choose}>
        <option value={null}>{t('common.all')}</option>
        {#if selectedProduct && !products.some(item => item.id === selectedProduct?.id)}<option value={selectedProduct.id}>{selectedProduct.sku} · {selectedProduct.name}</option>{/if}
        {#each products as product (product.id)}<option value={product.id}>{product.sku} · {product.name}</option>{/each}
      </select></label>
      <div class="button-group" role="group" aria-label={t('stock.product')}><button type="button" class="row-action" title={t('common.previous')} aria-label={`${t('stock.product')}: ${t('common.previous')}`} disabled={productsLoading || productOffset === 0} onclick={() => { productOffset -= limit; void loadProducts(); }}><ChevronLeft size={18} />{t('common.previous')}</button><button type="button" class="row-action" title={t('common.next')} aria-label={`${t('stock.product')}: ${t('common.next')}`} disabled={productsLoading || productOffset + limit >= productTotal} onclick={() => { productOffset += limit; void loadProducts(); }}><ChevronRight size={18} /></button></div>
    </form>
    {#if productsLoading}<p role="status">{t('common.loading')}</p>{:else if productsError}<p class="alert error" role="alert">{productsError}</p>{:else}<p class="field-help">{t('common.results', { count: productTotal })} · {t('common.pageOf', { page: Math.floor(productOffset / limit) + 1, total: Math.max(1, Math.ceil(productTotal / limit)) })}</p>{/if}
  </fieldset>
  <form class="toolbar" onsubmit={(event) => { event.preventDefault(); void load(true); }}>
    <label class="field">{t('common.from')}<input type="date" bind:value={from} max={to || undefined} onchange={() => void load(true)} /></label>
    <label class="field">{t('common.to')}<input type="date" bind:value={to} min={from || undefined} onchange={() => void load(true)} /></label>
    <button type="submit" disabled={loading}>{t('common.filter')}</button>
    <button type="button" disabled={loading || productsLoading} onclick={() => { productId = null; selectedProduct = null; query = ''; from = ''; to = ''; void load(true); void loadProducts(true); }}>{t('common.reset')}</button>
  </form>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>{:else if !error}<div class="table-wrap"><table><thead><tr><th>{t('common.date')}</th><th>{t('products.sku')}</th><th>{t('stock.product')}</th><th>{t('stock.kind')}</th><th class="numeric">{t('common.quantity')}</th><th>{t('common.reference')}</th><th>{t('common.reason')}</th><th>{t('common.user')}</th></tr></thead><tbody>
    {#each rows as movement (movement.id)}<tr><td>{formatDate(movement.createdAt)}</td><td>{movement.sku}</td><td>{movement.name}</td><td>{t(hasTranslation(`stock.${movement.kind}`) ? `stock.${movement.kind}` : 'common.none')}</td><td class="numeric">{quantity(movement.qty)}</td><td>{movement.documentId ?? t('common.none')}</td><td class="reason">{movement.reason || t('common.none')}</td><td>{movement.userId}</td></tr>{:else}<tr><td colspan="8" class="empty-state">{t('stock.empty')}</td></tr>{/each}
  </tbody></table></div><footer class="pagination"><span>{t('common.results', { count: total })}</span><div class="button-group"><button type="button" class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={offset === 0} onclick={() => { offset -= limit; void load(); }}><ChevronLeft size={18} />{t('common.previous')}</button><span>{t('common.pageOf', { page: Math.floor(offset / limit) + 1, total: Math.max(1, Math.ceil(total / limit)) })}</span><button type="button" class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={offset + limit >= total} onclick={() => { offset += limit; void load(); }}><ChevronRight size={18} /></button></div></footer>{/if}
</section>

<style>
  .reason { min-width: 10rem; max-width: 28rem; overflow-wrap: anywhere; }
</style>