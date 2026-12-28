<script lang="ts">
  import { stockIgnored } from '../../lib/settings.svelte';
  import { untrack } from 'svelte';
  import { Search } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { t } from '../../lib/i18n.svelte';
  import { errorMessage } from '../../lib/errors';
  import { group, quantity } from '../../lib/format';
  import { fixed } from '../../lib/money';
  import type { Product } from '../../lib/pos/cart';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import { arrowKeys } from '../../lib/ui/keyboard';

  /** Picks one variant of an item at the counter. */
  let { open = $bindable(false), product, priceLevelId, decimals, symbol, onpick }: {
    open?: boolean; product: Product | null; priceLevelId: number; decimals: number; symbol: string;
    onpick: (variant: Product) => void;
  } = $props();
  const limit = 100;
  let query = $state('');
  let variants = $state<Product[]>([]);
  let total = $state(0);
  let error = $state('');
  let loading = $state(false);
  let request = 0;
  let search = $state<HTMLInputElement>();

  async function load() {
    if (!product) return;
    const current = ++request;
    loading = true; error = '';
    try {
      const result = await execute<{ rows: Product[]; total: number }>('search_products', { query, categoryId: null, parentId: product.id, sellable: true, limit, offset: 0 });
      if (current === request) { variants = result.rows; total = result.total; }
    } catch (cause) { if (current === request) error = errorMessage(cause); }
    finally { if (current === request) loading = false; }
  }
  $effect(() => {
    if (open && product) untrack(() => { query = ''; variants = []; total = 0; void load(); });
  });
  /** The item's name is the dialog title, so only what sets a variant apart is repeated. */
  const short = (name: string) => product && name.startsWith(product.name) ? name.slice(product.name.length).replace(/^[\s,\-–·|/]+/, '') || name : name;
  const price = (variant: Product) => variant.prices.find(item => item.priceLevelId === priceLevelId)?.price;
</script>

<Dialog bind:open title={product?.name ?? ''} wide>
  <div class="variants">
    <div class="search search-field"><Search size={18} /><input bind:this={search} data-search aria-label={t('pos.searchVariant')} placeholder={t('pos.searchVariant')} bind:value={query} oninput={() => void load()} autocomplete="off" /></div>
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}
    <div class="variant-grid" aria-busy={loading} data-arrows use:arrowKeys={() => search?.focus()}>
      {#each variants as variant (variant.id)}
        <button type="button" class="product-tile" onclick={() => onpick(variant)}>
          <strong>{short(variant.name)}</strong>
          {#if !stockIgnored()}<span class="muted">{quantity(variant.stockQty)} {variant.unit}</span>{/if}
          <span class="price">{price(variant) === undefined ? '—' : `${group(fixed(price(variant) ?? 0, decimals))} ${symbol}`}</span>
        </button>
      {/each}
    </div>
    {#if !loading && !variants.length}<p class="muted">{t('pos.noResults')}</p>{/if}
    {#if total > variants.length}<p class="muted">{t('pos.moreVariants', { shown: variants.length, count: total })}</p>{/if}
  </div>
</Dialog>

<style>
  .variants { display: flex; flex-direction: column; gap: .75rem; }
  .variants .search-field input { border: 0; box-shadow: none; background: transparent; }
  .variant-grid { display: grid; grid-template-columns: repeat(auto-fill, minmax(160px, 1fr)); gap: .6rem; max-height: 55vh; overflow: auto; }
  .variant-grid .product-tile { min-height: 90px; gap: .35rem; }
</style>
