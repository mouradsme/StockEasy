<script module lang="ts">
  export interface Product {
    id: number; sku: string; name: string; unit: string; taxRate: number; cost: number;
    stockQty: number; minStock: number; active: boolean; categoryId: number | null; supplierId?: number | null;
    prices: { priceLevelId: number; price: number }[]; barcodes: string[];
    brandId?: number | null; parentId?: number | null; variantCount?: number;
    attributes?: { attributeId: number; value: string }[];
  }
  export interface PriceLevel { id: number; name: string; position: number; isDefault: boolean }
  export interface Category { id: number; name: string; unit?: string; qtyFormula?: string }
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { Save, X, Plus, Trash2 } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import MoneyInput from '../lib/ui/MoneyInput.svelte';
  import QtyInput from '../lib/ui/QtyInput.svelte';
  import { SIZE_UNITS, convertSize, UNITS, listAttributes, listBrands, type Attribute, type Brand } from '../lib/catalog/catalog';
  import Variants from './parts/Variants.svelte';

  let { id = router.params.id ? Number(router.params.id) : null, parentId = null, onsaved = () => navigate('products'), embedded = false, onclose = () => navigate('products'), onedit }:
    { id?: number | null; parentId?: number | null; embedded?: boolean; onsaved?: () => void; onclose?: () => void;
      /** Opens another product in the same editor (a variant, or the item a variant belongs to); null + parent creates a variant. */
      onedit?: (id: number | null, parentId?: number | null) => void } = $props();
  const editorId = $props.id();
  let product = $state<Omit<Product, 'id' | 'stockQty'>>({ sku: '', name: '', unit: 'U', taxRate: 0, cost: 0, minStock: 0, active: true, categoryId: null, supplierId: null, prices: [], barcodes: [], brandId: null, parentId: null, attributes: [] });
  let brands = $state<Brand[]>([]);
  let attributes = $state<Attribute[]>([]);
  let parentName = $state('');
  let addingAttribute = $state<number | null>(null);
  let useBarcodes = $state(false);
  let defaultTax = $state(0);
  let generalMinimum = $state(0);
  // A new product only asks for the essentials; reference, VAT, minimum and supplier come from the settings and can be changed when editing.
  const creating = $derived(id === null);
  /** Units picked for sizes typed in something else than the attribute's own unit. */
  let sizeUnits = $state<Record<number, string>>({});
  const inAttributeUnit = (item: { attributeId: number; value: string }) => {
    const attribute = attributes.find(entry => entry.id === item.attributeId);
    const chosen = sizeUnits[item.attributeId];
    return attribute?.dimension && chosen ? { ...item, value: convertSize(item.value, chosen, attribute.unit || 'm') } : item;
  };
  let suppliers = $state<{ id: number; name: string }[]>([]);
  let levels = $state<PriceLevel[]>([]);
  let categories = $state<Category[]>([]);
  let initialStock = $state(0);
  let decimals = $state(2);
  let loading = $state(true);
  let ready = $state(false);
  let pending = $state(false);
  let error = $state('');
  let saved = $state(false);
  let alive = true;

  async function load() {
    loading = true; error = ''; sizeUnits = {};
    try {
      const [nextBrands, nextAttributes, parent] = await Promise.all([
        listBrands().catch(() => []), listAttributes().catch(() => []),
        parentId !== null && id === null ? execute<Product>('get_product', { id: parentId }) : Promise.resolve(null),
      ]);
      const [nextCategories, nextLevels, existing, settings, supplierList] = await Promise.all([
        execute<Category[]>('list_categories'), execute<PriceLevel[]>('list_price_levels'),
        id === null ? Promise.resolve(null) : execute<Product>('get_product', { id }),
        execute<Record<string, string>>('get_settings'),
        execute<{ rows: { id: number; name: string }[] }>('list_suppliers', { limit: 500, offset: 0, includeInactive: true }).catch(() => ({ rows: [] }))
      ]);
      if (!alive) return;
      decimals = Number(settings['currency.decimals'] ?? '2');
      useBarcodes = settings['products.useBarcodes'] === '1';
      defaultTax = Number(settings['products.defaultTax'] ?? '0');
      generalMinimum = Number(settings['stock.lowThreshold'] ?? '0');
      categories = nextCategories; levels = nextLevels; suppliers = supplierList.rows; brands = nextBrands; attributes = nextAttributes;
      if (existing) product = { ...existing, attributes: existing.attributes ?? [] };
      else if (parent) {
        // A new variant starts as a copy of its item, without stock or barcodes.
        product = { ...parent, sku: '', name: `${parent.name} `, barcodes: [], parentId: parent.id, attributes: [...(parent.attributes ?? [])], active: true };
      } else {
        product.taxRate = Number.isSafeInteger(defaultTax) && defaultTax >= 0 && defaultTax <= 10000 ? defaultTax : 0;
        if (can('prices.edit')) product.prices = levels.map(level => ({ priceLevelId: level.id, price: 0 }));
      }
      const parentOf = product.parentId ?? null;
      parentName = parentOf ? (parent?.name ?? (await execute<Product>('get_product', { id: parentOf }).catch(() => null))?.name ?? '') : '';
      ready = true;
    } catch (cause) { if (alive) error = errorMessage(cause); }
    finally { if (alive) loading = false; }
  }
  onMount(() => { void load(); return () => { alive = false; }; });
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (pending || loading || !ready || !can('products.edit')) return;
    pending = true; error = ''; saved = false;
    try {
      await execute('save_product', { ...product, attributes: (product.attributes ?? []).filter(item => item.value.trim() || attributes.find(entry => entry.id === item.attributeId)?.atSale).map(inAttributeUnit), id, initialStock: id === null && can('stock.adjust') ? initialStock : null });
      saved = true; onsaved();
    } catch (cause) { error = errorMessage(cause); }
    finally { pending = false; }
  }
</script>

<section aria-label={t(id === null ? 'products.new' : 'products.edit')}>
  {#if !embedded}<header class="page-header"><h2>{t(id === null ? 'products.new' : 'products.edit')}</h2><button class="icon-button" title={t('common.close')} aria-label={t('common.close')} disabled={pending} onclick={onclose}><X size={18} /></button></header>{/if}
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if saved}<p class="alert success" role="status">{t('common.saved')}</p>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>{:else if !ready}<button onclick={() => void load()}>{t('common.retry')}</button>{:else}
    <form onsubmit={save}>
      <fieldset disabled={pending || !can('products.edit')}>
        <div class="form-grid">
          {#if !creating}<div class="field"><label for={`${editorId}-sku`}>{t('products.sku')}</label><input id={`${editorId}-sku`} bind:value={product.sku} maxlength={100} placeholder={t('products.skuAuto')} aria-describedby={`${editorId}-sku-help`} /><span id={`${editorId}-sku-help`} class="field-help">{t('products.skuHelp')}</span></div>{/if}
          <label class="field">{t('products.name')}<input bind:value={product.name} required maxlength={300} /></label>
          {#if id === null && can('stock.adjust')}<label class="field" for={`${editorId}-initial`}>{t('products.initialStock')}<QtyInput id={`${editorId}-initial`} bind:value={initialStock} min={0} required /></label>{/if}
        </div>
        <!-- Closed to keep the form short; a wrong value inside opens it so the browser can point at it. -->
        <details class="more" oninvalidcapture={(event) => event.currentTarget.open = true}>
          <summary>{t('supply.moreDetails')}</summary>
          <div class="form-grid">
          <div class="field"><label for={`${editorId}-unit`}>{t('products.unit')}</label><select id={`${editorId}-unit`} bind:value={product.unit} required>{#each UNITS as unit}<option value={unit}>{t(`products.unit${unit}`)}</option>{/each}</select></div>
          <label class="field">{t('products.category')}<select bind:value={product.categoryId} onchange={() => { const unit = categories.find(category => category.id === product.categoryId)?.unit; if (unit && creating) product.unit = unit; }}><option value={null}>{t('common.none')}</option>{#each categories as category}<option value={category.id}>{category.name}</option>{/each}</select></label>
          {#if brands.length}<label class="field">{t('products.brand')}<select bind:value={product.brandId}><option value={null}>{t('common.none')}</option>{#each brands as brand}<option value={brand.id}>{brand.name}</option>{/each}</select></label>{/if}
          {#if suppliers.length && !creating}<label class="field">{t('products.supplier')}<select bind:value={product.supplierId}><option value={null}>{t('common.none')}</option>{#each suppliers as supplier}<option value={supplier.id}>{supplier.name}</option>{/each}</select></label>{/if}
          <label class="field" for={`${editorId}-cost`}>{t('products.cost')}<MoneyInput id={`${editorId}-cost`} bind:value={product.cost} {decimals} min={0} required /></label>
          {#if !creating}<label class="field" for={`${editorId}-tax`}>{t('products.tax')}<MoneyInput id={`${editorId}-tax`} bind:value={product.taxRate} min={0} max={10000} required /></label>
          <label class="field" for={`${editorId}-minimum`}>{t('products.minStock')}<QtyInput id={`${editorId}-minimum`} bind:value={product.minStock} min={0} required /></label>
          {/if}
          {#if !creating}<label class="checkbox"><input type="checkbox" bind:checked={product.active} />{t('products.active')}</label>{/if}
          </div>
        </details>
        {#if creating}<p class="field-help">{t('products.newDefaults', { tax: (defaultTax / 100).toLocaleString(), minimum: generalMinimum / 1000 })}</p>{/if}
      </fieldset>
      {#if product.parentId}<p class="field-help variant-of">{t('products.variantOf')} {#if onedit}<button type="button" class="link-button" onclick={() => onedit?.(product.parentId ?? null)}>{parentName}</button>{:else}<strong>{parentName}</strong>{/if}</p>{/if}
      {#if attributes.length}<fieldset disabled={pending || !can('products.edit')}>
        <legend>{t('products.attributes')}</legend>
        <div class="form-grid">
          {#each product.attributes ?? [] as item, index (item.attributeId)}
            {@const attribute = attributes.find(entry => entry.id === item.attributeId)}
            <div class="field"><label for={`${editorId}-attr-${item.attributeId}`}>{attribute?.name ?? '?'}{attribute?.unit && !attribute.dimension ? ` (${attribute.unit})` : ''}</label>
              <div class="toolbar attribute-row"><input id={`${editorId}-attr-${item.attributeId}`} bind:value={product.attributes![index].value} maxlength={100} list={`${editorId}-values-${item.attributeId}`} placeholder={attribute?.atSale ? t('products.atSale') : ''} />
              {#if attribute?.dimension}<select class="size-unit" aria-label={`${t('products.attributeUnit')} ${attribute.name}`} value={sizeUnits[item.attributeId] ?? (attribute.unit || 'm')} onchange={(event) => sizeUnits[item.attributeId] = event.currentTarget.value}>{#each !attribute.unit || SIZE_UNITS.includes(attribute.unit) ? SIZE_UNITS : [attribute.unit, ...SIZE_UNITS] as option}<option value={option}>{option}</option>{/each}</select>{/if}
              <button type="button" class="icon-button" title={t('common.delete')} aria-label={`${t('common.delete')} ${attribute?.name ?? ''}`} onclick={() => product.attributes = (product.attributes ?? []).filter(entry => entry.attributeId !== item.attributeId)}><Trash2 size={16} /></button></div>
              <datalist id={`${editorId}-values-${item.attributeId}`}>{#each attribute?.values ?? [] as value}<option {value}></option>{/each}</datalist>
            </div>
          {/each}
        </div>
        {#if attributes.some(attribute => !(product.attributes ?? []).some(item => item.attributeId === attribute.id))}
          <div class="toolbar"><select aria-label={t('products.addAttribute')} bind:value={addingAttribute}><option value={null}>{t('products.addAttribute')}</option>{#each attributes.filter(attribute => !(product.attributes ?? []).some(item => item.attributeId === attribute.id)) as attribute}<option value={attribute.id}>{attribute.name}</option>{/each}</select>
          <button type="button" disabled={addingAttribute === null} onclick={() => { if (addingAttribute !== null) { product.attributes = [...(product.attributes ?? []), { attributeId: addingAttribute, value: '' }]; addingAttribute = null; } }}><Plus size={16} />{t('common.add')}</button></div>
        {/if}
      </fieldset>{/if}
      <fieldset disabled={pending || !can('products.edit') || !can('prices.edit')}>
        <legend>{t('products.prices')}</legend>
        <div class="form-grid">{#each levels as level}
          {@const index = product.prices.findIndex(price => price.priceLevelId === level.id)}
          {#if index >= 0}<label class="field" for={`${editorId}-price-${level.id}`}>{level.name}<MoneyInput id={`${editorId}-price-${level.id}`} bind:value={product.prices[index].price} {decimals} min={0} required /></label>
          {:else if can('products.edit') && can('prices.edit')}<button type="button" onclick={() => product.prices = [...product.prices, { priceLevelId: level.id, price: 0 }]}><Plus size={16} />{level.name}</button>{/if}
        {/each}</div>
      </fieldset>
      {#if useBarcodes || product.barcodes.length}<fieldset disabled={pending || !can('products.edit')}>
        <legend>{t('products.barcodes')}</legend>
        {#each product.barcodes as _, index}<div class="toolbar"><input aria-label={t('products.barcode')} bind:value={product.barcodes[index]} required maxlength={200} />{#if can('products.edit')}<button type="button" class="row-action danger-action danger" title={t('common.delete')} aria-label={t('common.delete')} onclick={() => product.barcodes = product.barcodes.filter((_, position) => position !== index)}><Trash2 size={16} />{t('common.delete')}</button>{/if}</div>{/each}
        {#if can('products.edit')}<button type="button" disabled={product.barcodes.length >= 100} onclick={() => product.barcodes = [...product.barcodes, '']}><Plus size={16} />{t('products.addBarcode')}</button>{/if}
      </fieldset>{/if}
      {#if id !== null && !product.parentId}<Variants productId={id} {attributes} {brands} {decimals} defaultLevel={levels.find(level => level.isDefault)?.id ?? null} onedit={(variant, parent) => onedit?.(variant, parent)} />{/if}
      <footer class="dialog-footer"><button type="button" disabled={pending} onclick={onclose}>{t('common.cancel')}</button>{#if can('products.edit')}<button type="submit" disabled={pending || saved}><Save size={16} />{t(pending ? 'common.saving' : 'common.save')}</button>{/if}</footer>
    </form>
  {/if}
</section>

<style>
  .more summary { cursor:pointer; font-weight:600; color:var(--primary); padding-block:.35rem; }
  .more[open] summary { margin-bottom:.75rem; }
  .attribute-row { flex-wrap: nowrap; }
  .variant-of { margin-block: .5rem; }
  .size-unit { width: auto; }
</style>