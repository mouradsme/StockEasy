<script lang="ts">
  import { onMount } from 'svelte';
  import { ArrowLeft, ClipboardPlus, HandCoins, Pencil, Phone, MapPin } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { router, navigate } from '../lib/router.svelte';
  import { date, money, quantity } from '../lib/format';
  import { toast } from '../lib/ui/toast.svelte.ts';
  import PurchaseList from './supply/PurchaseList.svelte';
  import PurchaseEditor from './supply/PurchaseEditor.svelte';
  import SupplierEditor from './supply/SupplierEditor.svelte';
  import PayDialog from './supply/PayDialog.svelte';
  import type { PurchaseDraft, Supplier, SupplierPayment } from './supply/types';
  interface LinkedProduct { id: number; sku: string; name: string; unit: string; cost: number; stockQty: number; threshold: number }
  interface Detail extends Omit<Supplier, 'products'> { products: LinkedProduct[]; payments: SupplierPayment[] }
  const id = Number(router.params.id);
  let supplier = $state<Detail | null>(null);
  let loading = $state(true);
  let error = $state('');
  let revision = $state(0);
  let editing = $state(false);
  let purchaseOpen = $state(false);
  let purchaseId = $state<number | null>(null);
  let draft = $state<PurchaseDraft | null>(null);
  let supplierEditing = $state(false);
  let paying = $state(false);
  let alive = true;
  async function load() {
    loading = true; error = '';
    try { const result = await execute<Detail>('get_supplier', { id }); if (alive) supplier = result; }
    catch (cause) { if (alive) error = errorMessage(cause); } finally { if (alive) loading = false; }
  }
  onMount(() => { void load(); return () => { alive = false; }; });
  function changed() { revision++; void load(); }
  function reorderLow() {
    if (!supplier) return;
    const low = supplier.products.filter(product => product.stockQty <= product.threshold);
    draft = { supplierId: id, lines: low.map(product => ({ productId: product.id, sku: product.sku, name: product.name, unit: product.unit, qty: Math.max(1000, Math.ceil((product.threshold * 2 - product.stockQty) / 1000) * 1000), unitCost: product.cost, stockQty: product.stockQty })) };
    purchaseId = null; purchaseOpen = true;
  }
</script>

<div class="page">
  <button class="ghost back" onclick={() => navigate('supply', { tab: 'suppliers' })}><ArrowLeft size={18} />{t('supply.backToSuppliers')}</button>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if loading && !supplier}<p role="status">{t('common.loading')}</p>{:else if supplier}
    <header class="page-header">
      <div>
        <h1>{supplier.name}</h1>
        <p class="contact">{#if supplier.phone}<span><Phone size={16} />{supplier.phone}</span>{/if}{#if supplier.address}<span><MapPin size={16} />{supplier.address}</span>{/if}</p>
      </div>
      <div class="button-group">
        {#if can('supply.edit')}<button onclick={() => supplierEditing = true}><Pencil size={17} />{t('common.edit')}</button>{/if}
        {#if can('supply.pay') && supplier.owed > 0}<button onclick={() => paying = true}><HandCoins size={18} />{t('supply.paySupplier')}</button>{/if}
        {#if can('supply.edit') && supplier.active}<button class="primary" onclick={() => { draft = { supplierId: id, lines: [] }; purchaseId = null; purchaseOpen = true; }}><ClipboardPlus size={18} />{t('supply.newPurchase')}</button>{/if}
      </div>
    </header>
    <div class="stats">
      <div class="card stat"><span class="stat-label">{t('supply.weOwe')}</span><strong class="stat-value" class:owing={supplier.owed > 0}>{money(supplier.owed)}</strong></div>
      <div class="card stat"><span class="stat-label">{t('supply.products')}</span><strong class="stat-value">{supplier.products.length}</strong></div>
    </div>
    <section class="card panel span">
      <div class="panel-head"><h2>{t('supply.purchasesOfSupplier')}</h2></div>
      <PurchaseList compact supplierId={id} {revision} onopen={value => { purchaseId = value; draft = null; purchaseOpen = true; }} />
    </section>
    <section class="card panel span">
      <div class="panel-head"><h2>{t('supply.productsOfSupplier')}</h2>{#if can('supply.edit') && supplier.products.some(product => product.stockQty <= product.threshold)}<button onclick={reorderLow}><ClipboardPlus size={17} />{t('supply.reorderLow')}</button>{/if}</div>
      {#if supplier.products.length}
        <div class="table-wrap"><table>
          <thead><tr><th>{t('supply.product')}</th><th class="numeric">{t('supply.inStock')}</th><th class="numeric">{t('supply.minimum')}</th><th class="numeric">{t('supply.lastCost')}</th></tr></thead>
          <tbody>{#each supplier.products as product (product.id)}<tr><td><strong>{product.name}</strong></td><td class="numeric"><span class:low={product.stockQty <= product.threshold}>{quantity(product.stockQty)}</span> <span class="muted">{product.unit}</span></td><td class="numeric muted">{quantity(product.threshold)}</td><td class="numeric">{money(product.cost)}</td></tr>{/each}</tbody>
        </table></div>
      {:else}<p class="muted">{t('supply.noLinkedProducts')}</p>{/if}
    </section>
    {#if supplier.payments.length}
      <section class="card panel span">
        <div class="panel-head"><h2>{t('supply.paymentsMade')}</h2></div>
        <div class="table-wrap"><table>
          <thead><tr><th>{t('supply.date')}</th><th>{t('supply.number')}</th><th>{t('supply.paidWith')}</th><th class="numeric">{t('supply.amountPaid')}</th></tr></thead>
          <tbody>{#each supplier.payments as payment (payment.id)}<tr><td>{date(payment.createdAt)}</td><td>{payment.number ?? ''}</td><td>{t(`print.${payment.method}`)}{#if payment.note}<div class="field-help">{payment.note}</div>{/if}</td><td class="numeric">{money(payment.amount)}</td></tr>{/each}</tbody>
        </table></div>
      </section>
    {/if}
    <PayDialog bind:open={paying} supplierId={id} supplierName={supplier.name} remaining={supplier.owed} ondone={() => { toast('supply.paymentSaved'); changed(); }} />
  {/if}
</div>

<PurchaseEditor bind:open={purchaseOpen} id={purchaseId} {draft} onchanged={changed} />
<SupplierEditor bind:open={supplierEditing} {id} onsaved={() => { toast('common.saved'); changed(); }} />

<style>
  .back { margin-bottom: .75rem; }
  .contact { display: flex; flex-wrap: wrap; gap: 1.25rem; margin: .35rem 0 0; color: var(--muted); }
  .contact span { display: inline-flex; align-items: center; gap: .35rem; }
  .stat-value { font-size: 1.5rem; font-family: var(--font-heading); }
  .owing { color: var(--warning); }
  .low { color: var(--danger); font-weight: 700; }
</style>
