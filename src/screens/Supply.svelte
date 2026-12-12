<script lang="ts">
  import { ClipboardPlus, ClipboardList, FileText, Truck, UserPlus } from 'lucide-svelte';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { router, navigate } from '../lib/router.svelte';
  import { toast } from '../lib/ui/toast.svelte.ts';
  import RestockList from './supply/RestockList.svelte';
  import PurchaseList from './supply/PurchaseList.svelte';
  import SupplierList from './supply/SupplierList.svelte';
  import PurchaseEditor from './supply/PurchaseEditor.svelte';
  import SupplierEditor from './supply/SupplierEditor.svelte';
  import type { PurchaseDraft } from './supply/types';
  type Tab = 'restock' | 'purchases' | 'suppliers';
  const tabs: { id: Tab; icon: typeof Truck }[] = [{ id: 'restock', icon: ClipboardList }, { id: 'purchases', icon: FileText }, { id: 'suppliers', icon: Truck }];
  const tab = $derived<Tab>(tabs.some(item => item.id === router.params.tab) ? router.params.tab as Tab : 'restock');
  let revision = $state(0);
  let editing = $state(false);
  let purchaseId = $state<number | null>(null);
  let draft = $state<PurchaseDraft | null>(null);
  let supplierEditing = $state(false);
  let supplierId = $state<number | null>(null);
  function openPurchase(id: number) { purchaseId = id; draft = null; editing = true; }
  function newPurchase(next: PurchaseDraft | null = null) { purchaseId = null; draft = next; editing = true; }
  function editSupplier(id: number | null) { supplierId = id; supplierEditing = true; }
  function changed() { revision++; }
</script>

<div class="page">
  <header class="page-header">
    <div><h1>{t('supply.title')}</h1><p class="muted subtitle">{t('supply.subtitle')}</p></div>
    <div class="button-group">
      {#if tab === 'suppliers' && can('supply.edit')}<button onclick={() => editSupplier(null)}><UserPlus size={18} />{t('supply.newSupplier')}</button>{/if}
      {#if can('supply.edit')}<button class="primary" onclick={() => newPurchase()}><ClipboardPlus size={18} />{t('supply.newPurchase')}</button>{/if}
    </div>
  </header>
  <nav class="tabs big-tabs" aria-label={t('supply.title')}>
    {#each tabs as item}<button aria-current={tab === item.id ? "page" : undefined} class:active={tab === item.id} onclick={() => navigate('supply', { tab: item.id })}><item.icon size={19} />{t(`supply.tab_${item.id}`)}</button>{/each}
  </nav>
  {#if tab === 'restock'}<RestockList {revision} onprepare={next => newPurchase(next)} />
  {:else if tab === 'purchases'}<PurchaseList {revision} onopen={openPurchase} />
  {:else}<SupplierList {revision} onedit={editSupplier} onorder={id => newPurchase({ supplierId: id, lines: [] })} />{/if}
</div>

<PurchaseEditor bind:open={editing} id={purchaseId} {draft} onchanged={changed} />
<SupplierEditor bind:open={supplierEditing} id={supplierId} onsaved={() => { toast('common.saved'); changed(); }} />

<style>
  .subtitle { margin: .2rem 0 0; }
  .big-tabs button { font-size: 1.02rem; display: inline-flex; align-items: center; gap: .5rem; }
</style>
