<script lang="ts">
  import DateInput from '../../lib/ui/DateInput.svelte';
  import { tick } from 'svelte';
  import { Search, Plus, Minus, Trash2, Save, Printer, PackageCheck, HandCoins, Ban, UserPlus, Check } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { errorMessage } from '../../lib/errors';
  import { t } from '../../lib/i18n.svelte';
  import { can } from '../../lib/session.svelte';
  import { setting } from '../../lib/settings.svelte';
  import { date, money, quantity } from '../../lib/format';
  import { toast } from '../../lib/ui/toast.svelte.ts';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import QtyInput from '../../lib/ui/QtyInput.svelte';
  import MoneyInput from '../../lib/ui/MoneyInput.svelte';
  import type { Product } from '../ProductEditor.svelte';
  import SupplierEditor from './SupplierEditor.svelte';
  import ReceiveDialog from './ReceiveDialog.svelte';
  import PayDialog from './PayDialog.svelte';
  import { printPurchase } from './purchasePrint';
  import { lineTotal, statusTone, type Purchase, type PurchaseDraft, type PurchaseLine, type PurchaseStatus, type Supplier } from './types';
  let { open = $bindable(false), id = null, draft = null, onchanged }: {
    open?: boolean; id?: number | null; draft?: PurchaseDraft | null; onchanged?: () => void;
  } = $props();
  const today = () => new Date(Date.now() - new Date().getTimezoneOffset() * 60000).toISOString().slice(0, 10);
  let purchaseId = $state<number | null>(null);
  let supplierId = $state<number | null>(null);
  let purchaseDate = $state(today());
  let note = $state('');
  let lines = $state<PurchaseLine[]>([]);
  let status = $state<PurchaseStatus>('draft');
  let number = $state<string | null>(null);
  let paid = $state(0);
  let receivedAt = $state<string | null>(null);
  let suppliers = $state<Supplier[]>([]);
  let query = $state('');
  let results = $state<Product[]>([]);
  let searching = $state(false);
  let loading = $state(false);
  let ready = $state(false);
  let pending = $state(false);
  let error = $state('');
  let addingSupplier = $state(false);
  let receiving = $state(false);
  let paying = $state(false);
  let searchInput = $state<HTMLInputElement>();
  let generation = 0;
  let searchGeneration = 0;
  const decimals = $derived(Number(setting('currency.decimals', '2')));
  const editable = $derived(status === 'draft' || status === 'ordered');
  const total = $derived(lines.reduce((sum, line) => sum + lineTotal(line), 0));
  const remaining = $derived(Math.max(0, total - paid));
  const supplierName = $derived(suppliers.find(item => item.id === supplierId)?.name ?? '');
  const mayEdit = $derived(can('supply.edit'));
  const step = $derived(status === 'received' ? (remaining > 0 ? 3 : 4) : 1);
  const title = $derived(purchaseId === null ? t('supply.newPurchase') : number ? t('supply.purchaseNumbered', { number }) : t('supply.purchaseDraft'));

  async function loadSuppliers() {
    const result = await execute<{ rows: Supplier[] }>('list_suppliers', { limit: 500, offset: 0, includeInactive: false });
    suppliers = result.rows;
  }
  async function load() {
    const request = ++generation;
    loading = true; ready = false; error = ''; query = ''; results = [];
    try {
      const [, found] = await Promise.all([loadSuppliers(), id === null ? Promise.resolve(null) : execute<Purchase>('get_purchase', { id })]);
      if (request !== generation) return;
      if (found) {
        purchaseId = found.id; supplierId = found.supplierId; purchaseDate = found.date; note = found.note; status = found.status;
        number = found.number; paid = found.paid; receivedAt = found.receivedAt; lines = found.lines;
        if (!suppliers.some(item => item.id === found.supplierId)) suppliers = [...suppliers, { id: found.supplierId, name: found.supplierName } as Supplier];
      } else {
        purchaseId = null; supplierId = draft?.supplierId ?? null; purchaseDate = today(); note = ''; status = 'draft';
        number = null; paid = 0; receivedAt = null; lines = draft?.lines.map(line => ({ ...line })) ?? [];
      }
      ready = true;
      await tick();
      if (editable && supplierId !== null) searchInput?.focus();
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  $effect(() => { if (open) void load(); else generation++; });

  async function search() {
    const request = ++searchGeneration;
    const text = query.trim();
    if (!text) { results = []; return; }
    searching = true;
    try {
      const result = await execute<{ rows: Product[] }>('search_products', { query: text, limit: 8, offset: 0 });
      if (request === searchGeneration) results = result.rows;
    } catch (cause) { if (request === searchGeneration) error = errorMessage(cause); }
    finally { if (request === searchGeneration) searching = false; }
  }
  async function enter(event: KeyboardEvent) {
    if (event.key !== 'Enter') return;
    event.preventDefault();
    const text = query.trim();
    if (!text) return;
    try {
      const found = await execute<Product | null>('lookup_barcode', { code: text });
      if (found) { add(found); return; }
    } catch {}
    if (results.length === 1) add(results[0]);
  }
  function add(product: Product) {
    const existing = lines.find(line => line.productId === product.id);
    if (existing) existing.qty += 1000;
    else lines.push({ productId: product.id, sku: product.sku, name: product.name, unit: product.unit, qty: 1000, unitCost: product.cost, stockQty: product.stockQty });
    query = ''; results = [];
    searchInput?.focus();
  }
  function step1(line: PurchaseLine, delta: number) { line.qty = Math.max(1000, Math.round(line.qty / 1000) * 1000 + delta); }
  function remove(index: number) { lines.splice(index, 1); }

  /** Saves the lines; returns the purchase id, or null when something is missing. */
  async function save(): Promise<number | null> {
    error = '';
    if (supplierId === null) { error = t('supply.chooseSupplierFirst'); return null; }
    if (!lines.length) { error = t('supply.addProductsFirst'); return null; }
    const result = await execute<{ id: number }>('save_purchase', {
      id: purchaseId, supplierId, date: purchaseDate, note: note.trim(),
      lines: lines.map(line => ({ productId: line.productId, qty: line.qty, unitCost: line.unitCost })),
    });
    purchaseId = result.id;
    return result.id;
  }
  async function run(action: () => Promise<void>) {
    if (pending) return;
    pending = true; error = '';
    try { await action(); } catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
  const saveForLater = () => run(async () => {
    if (await save() === null) return;
    toast('supply.savedForLater'); onchanged?.(); open = false;
  });
  const printOrder = () => run(async () => {
    let target = purchaseId;
    if (editable) {
      target = await save(); if (target === null) return;
      if (status === 'draft') { const result = await execute<{ number: string }>('order_purchase', { id: target }); number = result.number; status = 'ordered'; }
      onchanged?.();
    }
    if (target !== null) await printPurchase(await execute<Purchase>('get_purchase', { id: target }));
  });
  const startReceive = () => run(async () => {
    if (await save() === null) return;
    onchanged?.(); receiving = true;
  });
  function received(numberValue: string, count: number) {
    toast('supply.receivedToast', 'success', { number: numberValue, count });
    onchanged?.(); open = false;
  }
  const cancelPurchase = () => {
    if (!window.confirm(t(status === 'received' ? 'supply.confirmCancelReceived' : 'supply.confirmCancel'))) return;
    void run(async () => { await execute('cancel_purchase', { id: purchaseId }); toast('supply.cancelledToast'); onchanged?.(); open = false; });
  };
  const deleteDraft = () => {
    if (!window.confirm(t('supply.confirmDelete'))) return;
    void run(async () => { await execute('delete_purchase', { id: purchaseId }); toast('supply.deletedToast'); onchanged?.(); open = false; });
  };
  async function supplierAdded(newId: number) {
    try { await loadSuppliers(); supplierId = newId; await tick(); searchInput?.focus(); } catch (cause) { error = errorMessage(cause); }
  }
  async function paidDone() { toast('supply.paymentSaved'); onchanged?.(); await load(); }
</script>

<Dialog bind:open {title} busy={pending} wide>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>{:else if !ready}<button type="button" onclick={() => void load()}>{t('common.retry')}</button>{:else}
    {#if status === 'cancelled'}<p class="alert error">{t('supply.isCancelled')}</p>{:else}
      <ol class="progress" aria-label={t('supply.progress')}>
        {#each [1, 2, 3] as item}<li class:done={step > item} class:current={step === item}><span class="dot">{#if step > item}<Check size={16} />{:else}{item}{/if}</span>{t(`supply.step${item}`)}</li>{/each}
      </ol>
    {/if}
    <div class="head-grid">
      <label class="field supplier-field">{t('supply.supplier')}
        <div class="inline">
          <select bind:value={supplierId} disabled={!editable || pending} required>
            <option value={null} disabled>{t('supply.chooseSupplier')}</option>
            {#each suppliers as item}<option value={item.id}>{item.name}</option>{/each}
          </select>
          {#if editable && mayEdit}<button type="button" disabled={pending} onclick={() => addingSupplier = true}><UserPlus size={18} />{t('supply.newSupplierShort')}</button>{/if}
        </div>
      </label>
      <label class="field date-field">{t('supply.date')}<DateInput bind:value={purchaseDate} disabled={!editable || pending} required /></label>
      {#if status !== 'draft'}<div class="field"><span>{t('supply.status')}</span><span class="badge big {statusTone[status]}">{t(`supply.status_${status}`)}</span>{#if receivedAt}<small class="field-help">{t('supply.receivedOn', { date: date(receivedAt) })}</small>{/if}</div>{/if}
    </div>

    {#if editable}
      <div class="search-box">
        <label class="field">{t('supply.addProduct')}
          <span class="search-input"><Search size={18} /><input bind:this={searchInput} bind:value={query} oninput={() => void search()} onkeydown={enter} placeholder={t('supply.searchProduct')} disabled={pending} autocomplete="off" /></span>
        </label>
        {#if query.trim()}
          <ul class="results" aria-live="polite">
            {#each results as product (product.id)}
              <li><button type="button" onclick={() => add(product)}><Plus size={18} /><span class="result-name">{product.name}</span><span class="muted">{t('supply.inStock')}: {quantity(product.stockQty)} {product.unit}</span></button></li>
            {:else}<li class="muted no-result">{searching ? t('common.loading') : t('supply.noProductFound')}</li>{/each}
          </ul>
        {/if}
      </div>
    {/if}

    <div class="table-wrap">
      <table class="lines">
        <thead><tr><th>{t('supply.product')}</th><th class="numeric">{t('supply.inStock')}</th><th>{t('supply.quantity')}</th><th>{t('supply.unitCost')}</th><th class="numeric">{t('supply.lineTotal')}</th>{#if editable}<th><span class="sr-only">{t('common.actions')}</span></th>{/if}</tr></thead>
        <tbody>
          {#each lines as line, index (line.productId)}
            <tr>
              <td><strong>{line.name}</strong><div class="field-help">{line.unit}</div></td>
              <td class="numeric muted">{line.stockQty === undefined ? '—' : quantity(line.stockQty)}</td>
              <td>{#if editable}<div class="qty">
                  <button type="button" class="icon-button" aria-label={t('supply.less', { name: line.name })} title={t('supply.less', { name: line.name })} disabled={pending || line.qty <= 1000} onclick={() => step1(line, -1000)}><Minus size={18} /></button>
                  <QtyInput bind:value={line.qty} min={1} aria-label={t('supply.quantityOf', { name: line.name })} />
                  <button type="button" class="icon-button" aria-label={t('supply.more', { name: line.name })} title={t('supply.more', { name: line.name })} disabled={pending} onclick={() => step1(line, 1000)}><Plus size={18} /></button>
                </div>{:else}{quantity(line.qty)}{/if}</td>
              <td>{#if editable}<div class="cost"><MoneyInput bind:value={line.unitCost} {decimals} min={0} aria-label={t('supply.unitCostOf', { name: line.name })} /></div>{:else}{money(line.unitCost)}{/if}</td>
              <td class="numeric"><strong>{money(lineTotal(line))}</strong></td>
              {#if editable}<td><button type="button" class="ghost danger-text nowrap" disabled={pending} onclick={() => remove(index)}><Trash2 size={17} />{t('supply.remove')}</button></td>{/if}
            </tr>
          {:else}
            <tr><td colspan={editable ? 6 : 5} class="empty-state">{t(editable ? 'supply.emptyLines' : 'supply.noLines')}</td></tr>
          {/each}
        </tbody>
      </table>
    </div>

    <div class="totals">
      <div><span>{t('supply.total')}</span><strong class="grand">{money(total)}</strong></div>
      {#if status === 'received'}
        <div><span>{t('supply.alreadyPaid')}</span><strong>{money(paid)}</strong></div>
        <div class:owing={remaining > 0}><span>{t('supply.stillOwed')}</span><strong>{money(remaining)}</strong></div>
      {/if}
    </div>
    {#if editable || note}<label class="field">{t('supply.noteOptional')}<textarea bind:value={note} rows="2" maxlength={10000} disabled={!editable || pending}></textarea></label>{/if}
  {/if}

  {#snippet footer()}
    {#if ready}
      <div class="footer-start">
        {#if purchaseId !== null && status === 'draft' && mayEdit}<button type="button" class="ghost danger-text" disabled={pending} onclick={deleteDraft}><Trash2 size={18} />{t('supply.deleteDraft')}</button>{/if}
        {#if purchaseId !== null && (status === 'ordered' || (status === 'received' && paid === 0)) && mayEdit}<button type="button" class="ghost danger-text" disabled={pending} onclick={cancelPurchase}><Ban size={18} />{t(status === 'received' ? 'supply.cancelReceived' : 'supply.cancelOrder')}</button>{/if}
      </div>
      {#if editable && mayEdit}
        <button type="button" disabled={pending} onclick={() => void saveForLater()}><Save size={18} />{t('supply.saveForLater')}</button>
        <button type="button" disabled={pending} onclick={() => void printOrder()}><Printer size={18} />{t('supply.printOrder')}</button>
        {#if can('stock.receive')}<button type="button" class="primary big" disabled={pending} onclick={() => void startReceive()}><PackageCheck size={20} />{t('supply.goodsReceived')}</button>{/if}
      {:else if status === 'received'}
        <button type="button" disabled={pending} onclick={() => void printOrder()}><Printer size={18} />{t('supply.print')}</button>
        {#if remaining > 0 && can('supply.pay')}<button type="button" class="primary big" disabled={pending} onclick={() => paying = true}><HandCoins size={20} />{t('supply.paySupplier')}</button>{/if}
      {/if}
    {/if}
  {/snippet}
</Dialog>

<SupplierEditor bind:open={addingSupplier} onsaved={id => void supplierAdded(id)} />
{#if purchaseId !== null}
  <ReceiveDialog bind:open={receiving} purchaseId={purchaseId} {supplierName} {total} {lines} ondone={received} />
  {#if supplierId !== null}<PayDialog bind:open={paying} {supplierId} {supplierName} purchaseId={purchaseId} label={t('supply.stillOwedOn', { number: number ?? '' })} {remaining} ondone={() => void paidDone()} />{/if}
{/if}

<style>
  .progress { display: flex; gap: .5rem; list-style: none; margin: 0 0 1rem; padding: 0; flex-wrap: wrap; }
  .progress li { display: flex; align-items: center; gap: .5rem; flex: 1 1 160px; padding: .55rem .8rem; border-radius: var(--radius); background: var(--surface-alt); color: var(--muted); font-weight: 600; }
  .progress .dot { display: grid; place-items: center; width: 1.7rem; height: 1.7rem; border-radius: 50%; border: 2px solid currentColor; flex-shrink: 0; font-size: .9rem; }
  .progress li.current { background: var(--primary-soft); color: var(--primary); }
  .progress li.done { color: var(--success); }
  .progress li.done .dot { background: var(--success); border-color: var(--success); color: var(--surface); }
  .head-grid { display: grid; grid-template-columns: minmax(0, 2fr) minmax(160px, 1fr) auto; gap: .75rem 1rem; align-items: end; margin-bottom: 1rem; }
  .inline { display: flex; gap: .5rem; }
  .inline select { flex: 1; min-width: 0; }
  .badge.big { font-size: .95rem; padding: .35rem .8rem; align-self: start; }
  .search-box { position: relative; margin-bottom: 1rem; }
  .search-input { display: flex; align-items: center; gap: .5rem; border: 2px solid var(--primary); border-radius: var(--radius); padding-inline: .75rem; background: var(--surface); }
  .search-input input { border: 0; box-shadow: none; padding-inline: 0; font-size: 1.05rem; }
  .search-input input:focus { outline: none; }
  .search-input:focus-within { box-shadow: 0 0 0 3px var(--primary-soft); }
  .results { list-style: none; margin: .35rem 0 0; padding: .25rem; border: 1px solid var(--border); border-radius: var(--radius); background: var(--surface); box-shadow: var(--shadow); display: grid; gap: 2px; }
  .results button { width: 100%; justify-content: flex-start; border: 0; box-shadow: none; background: transparent; gap: .75rem; }
  .results button:hover { background: var(--primary-soft); }
  .result-name { font-weight: 650; flex: 1; text-align: start; }
  .no-result { padding: .75rem; }
  .lines td { vertical-align: middle; }
  .qty { display: flex; align-items: center; gap: .35rem; }
  .qty :global(.field) { width: 6.5rem; }
  .qty :global(input), .cost :global(input) { text-align: center; font-size: 1.05rem; font-weight: 600; }
  .cost :global(.field) { width: 8.5rem; }
  .danger-text { color: var(--danger); }
  .totals { display: grid; justify-content: end; gap: .3rem; margin-block: 1rem; text-align: end; }
  .totals div { display: flex; justify-content: space-between; gap: 2rem; align-items: baseline; }
  .grand { font-size: 1.6rem; font-family: var(--font-heading); }
  .owing strong { color: var(--warning); font-size: 1.2rem; }
  .footer-start { margin-inline-end: auto; display: flex; gap: .5rem; }
  @media (max-width: 760px) { .head-grid { grid-template-columns: 1fr; } }
</style>
