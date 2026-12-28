<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus, Pencil, Wand2, Coins, RefreshCw } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { errorMessage } from '../../lib/errors';
  import { t } from '../../lib/i18n.svelte';
  import { can } from '../../lib/session.svelte';
  import { group, quantity } from '../../lib/format';
  import { fixed } from '../../lib/money';
  import type { Attribute, Brand } from '../../lib/catalog/catalog';
  import type { Product } from '../ProductEditor.svelte';

  /**
   * The variants of an item: each one is a product of its own (own reference, price and stock). They are added one by
   * one, or generated for every combination of chosen attribute values and brands.
   */
  let { productId, attributes, brands, decimals, defaultLevel, onedit }: {
    productId: number; attributes: Attribute[]; brands: Brand[]; decimals: number; defaultLevel: number | null;
    onedit?: (id: number | null, parentId?: number | null) => void;
  } = $props();
  const uid = $props.id();
  let variants = $state<Product[]>([]);
  let loading = $state(true);
  let pending = $state(false);
  let error = $state('');
  let notice = $state('');
  let generating = $state(false);
  /** Chosen values per attribute id; an attribute with no chosen value is not an axis. */
  let chosen = $state<Record<number, string[]>>({});
  let extra = $state<Record<number, string>>({});
  let chosenBrands = $state<number[]>([]);

  async function load() {
    loading = true; error = '';
    try {
      const result = await execute<{ rows: Product[] }>('search_products', { parentId: productId, includeInactive: true, limit: 500, offset: 0 });
      variants = result.rows;
    } catch (cause) { error = errorMessage(cause); }
    finally { loading = false; }
  }
  onMount(() => { void load(); });

  function openGenerator() {
    // Start from what the existing variants already use, so adding one value only creates the missing combinations.
    const next: Record<number, string[]> = {};
    for (const variant of variants) for (const item of variant.attributes ?? []) {
      const list = next[item.attributeId] ??= [];
      if (!list.some(value => value.toLocaleLowerCase() === item.value.toLocaleLowerCase())) list.push(item.value);
    }
    chosen = next; extra = {};
    chosenBrands = [...new Set(variants.map(variant => variant.brandId).filter((id): id is number => typeof id === 'number'))];
    generating = true; notice = '';
  }
  function valuesOf(attribute: Attribute): string[] {
    const typed = (extra[attribute.id] ?? '').split(/[;\n]|,(?!\d)|(?<!\d),/).map(value => value.trim()).filter(Boolean);
    return [...new Map([...(chosen[attribute.id] ?? []), ...typed].map(value => [value.toLocaleLowerCase(), value])).values()];
  }
  function toggle(attribute: Attribute, value: string) {
    const list = chosen[attribute.id] ?? [];
    chosen[attribute.id] = list.includes(value) ? list.filter(item => item !== value) : [...list, value];
  }
  // Counter attributes are typed at sale time, so they never make variants.
  const generated = $derived(attributes.filter(attribute => !attribute.atSale));
  const axes = $derived(generated.map(attribute => ({ attributeId: attribute.id, values: valuesOf(attribute) })).filter(axis => axis.values.length));
  const combinations = $derived(axes.length || chosenBrands.length ? axes.reduce((count, axis) => count * axis.values.length, 1) * Math.max(1, chosenBrands.length) : 0);

  async function generate() {
    if (pending || !combinations) return;
    pending = true; error = '';
    try {
      const result = await execute<{ created: number }>('generate_variants', { productId, axes, brandIds: chosenBrands });
      notice = t('products.variantsCreated', { count: result.created });
      generating = false;
      await load();
    } catch (cause) { error = errorMessage(cause); }
    finally { pending = false; }
  }
  async function applyPrices() {
    if (pending || !window.confirm(t('products.applyPricesConfirm', { count: variants.length }))) return;
    pending = true; error = '';
    try { const result = await execute<{ updated: number }>('apply_parent_prices', { id: productId }); notice = t('products.pricesApplied', { count: result.updated }); await load(); }
    catch (cause) { error = errorMessage(cause); }
    finally { pending = false; }
  }
  function price(variant: Product) {
    const found = variant.prices.find(item => item.priceLevelId === defaultLevel);
    return found ? group(fixed(found.price, decimals)) : t('common.none');
  }
</script>

<fieldset class="variants" disabled={pending}>
  <legend>{t('products.variants')} {#if variants.length}<span class="badge">{variants.length}</span>{/if}</legend>
  <p class="field-help">{t('products.variantsHelp')}</p>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if notice}<p class="alert success" role="status">{notice}</p>{/if}
  {#if can('products.edit')}<div class="toolbar">
    <button type="button" onclick={() => onedit?.(null, productId)}><Plus size={16} />{t('products.newVariant')}</button>
    <button type="button" aria-expanded={generating} onclick={() => generating ? generating = false : openGenerator()}><Wand2 size={16} />{t('products.generateVariants')}</button>
    {#if variants.length && can('prices.edit')}<button type="button" onclick={() => void applyPrices()}><Coins size={16} />{t('products.applyPrices')}</button>{/if}
    <button type="button" class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} onclick={() => void load()}><RefreshCw size={16} /></button>
  </div>{/if}

  {#if generating}
    <div class="generator">
      {#if !generated.length && !brands.length}<p class="field-help">{t('products.noAttributesYet')}</p>{/if}
      {#each generated as attribute (attribute.id)}
        <div class="axis">
          <strong>{attribute.name}{attribute.unit ? ` (${attribute.unit})` : ''}</strong>
          <div class="chips">
            {#each [...new Set([...attribute.values, ...(chosen[attribute.id] ?? [])])] as value}
              <label class="chip" class:on={(chosen[attribute.id] ?? []).includes(value)}><input type="checkbox" checked={(chosen[attribute.id] ?? []).includes(value)} onchange={() => toggle(attribute, value)} />{value}{attribute.unit}</label>
            {/each}
            <input class="extra" aria-label={`${t('products.otherValues')} ${attribute.name}`} placeholder={t('products.otherValues')} bind:value={extra[attribute.id]} />
          </div>
        </div>
      {/each}
      {#if brands.length}
        <div class="axis">
          <strong>{t('products.brands')}</strong>
          <div class="chips">{#each brands as brand (brand.id)}<label class="chip" class:on={chosenBrands.includes(brand.id)}><input type="checkbox" checked={chosenBrands.includes(brand.id)} onchange={() => chosenBrands = chosenBrands.includes(brand.id) ? chosenBrands.filter(id => id !== brand.id) : [...chosenBrands, brand.id]} />{brand.name}</label>{/each}</div>
        </div>
      {/if}
      <div class="toolbar"><span class="muted" id={`${uid}-count`}>{t('products.combinations', { count: combinations })}</span><button type="button" class="primary" aria-describedby={`${uid}-count`} disabled={!combinations || combinations > 2000} onclick={() => void generate()}><Wand2 size={16} />{t('products.generate')}</button></div>
    </div>
  {/if}

  {#if loading}<p role="status">{t('common.loading')}</p>{:else if variants.length}
    <div class="table-wrap"><table><thead><tr><th>{t('products.sku')}</th><th>{t('products.name')}</th><th class="numeric">{t('products.price')}</th><th class="numeric">{t('products.stock')}</th><th>{t('common.actions')}</th></tr></thead><tbody>
      {#each variants as variant (variant.id)}<tr class:inactive={!variant.active}><td>{variant.sku}</td><td>{variant.name}</td><td class="numeric">{price(variant)}</td><td class="numeric">{quantity(variant.stockQty)}</td><td>{#if onedit}<button type="button" class="row-action" aria-label={`${t('common.edit')} ${variant.name}`} onclick={() => onedit?.(variant.id)}><Pencil size={16} />{t('common.edit')}</button>{/if}</td></tr>{/each}
    </tbody></table></div>
  {/if}
</fieldset>

<style>
  .generator { display: flex; flex-direction: column; gap: .75rem; padding: .75rem; border: 1px dashed var(--border); border-radius: var(--radius); margin-block: .5rem; }
  .axis { display: flex; flex-direction: column; gap: .35rem; }
  .chips { display: flex; flex-wrap: wrap; gap: .35rem; align-items: center; }
  .chip { display: inline-flex; align-items: center; gap: .3rem; padding: .25rem .6rem; border: 1px solid var(--border); border-radius: 999px; cursor: pointer; font-size: .9rem; }
  .chip.on { border-color: var(--primary); background: var(--primary-soft); color: var(--primary); font-weight: 600; }
  .chip input { margin: 0; }
  .extra { max-width: 14rem; }
  tr.inactive { opacity: .55; }
</style>
