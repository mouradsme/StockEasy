<script lang="ts">
  import DateInput from '../lib/ui/DateInput.svelte';
  import { group, quantity } from '../lib/format';
  import { printDocument as printStored } from '../lib/printing';
  import { onMount, untrack } from 'svelte';
  import { ArrowLeft, Save, Check, Trash2, Plus, Search, Printer, Ban, ArrowRightLeft, CreditCard, ChevronLeft, ChevronRight } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t, locale } from '../lib/i18n.svelte';
  import { can, session } from '../lib/session.svelte';
  import { autoRegister, drawerSessionId } from '../lib/register.svelte';
  import { setting } from '../lib/settings.svelte';
  import { fixed as formatFixed, integer, lineTotals, roundDiv } from '../lib/money';
  import { defaultTemplate, render, printHtml, type DocumentKind, type PrintData, type Template } from '../lib/print';
  import MoneyInput from '../lib/ui/MoneyInput.svelte';
  import QtyInput from '../lib/ui/QtyInput.svelte';
  import FixedInput from '../lib/ui/FixedInput.svelte';
  import Dialog from '../lib/ui/Dialog.svelte';
  import { toast } from '../lib/ui/toast.svelte.ts';
  import { setNavigationGuard } from '../lib/router.svelte';
  import FormulaQtyDialog from './parts/FormulaQtyDialog.svelte';
  import { formulaOf, listAttributes, type Attribute, type CategoryInfo } from '../lib/catalog/catalog';

  let { documentId = null, kind = 'invoice', sourceDocumentId, onclose, onsaved, ondeleted }: {
    documentId?: number | null; kind?: DocumentKind; sourceDocumentId?: number | null;
    onclose?: () => void; onsaved?: (id: number) => void; ondeleted?: () => void;
  } = $props();
  interface Line { id: number; productId: number; sku: string; name: string; unit: string; qty: number; unitPrice: number; taxRate: number; discount: number; totalHt: number; totalTax: number; totalTtc: number; detail?: string }
  interface Document { id: number; kind: DocumentKind; status: 'draft' | 'validated' | 'cancelled'; number: string | null; date: string; customerId: number | null; priceLevelId: number; discount: number; totalHt: number; totalTax: number; totalTtc: number; paid: number; lines: Line[]; note: string }
  interface Product { id: number; sku: string; name: string; unit: string; taxRate: number; cost: number; prices: { priceLevelId: number; price: number }[]; categoryId?: number | null; attributes?: { attributeId: number; value: string }[] }
  interface Customer { id: number; name: string; active: boolean; priceLevelId: number | null }
  interface Level { id: number; name: string; isDefault: boolean }
  interface Register { id: number; name: string; openSession: { id: number; userId: number } | null }

  const currencyDecimals = $derived(Number(setting('currency.decimals', '2')));
  function fixed(value: number, decimals = currencyDecimals) { return decimals === 3 ? quantity(value) : group(formatFixed(value, decimals)); }

  function today() {
    const now = new Date();
    return `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
  }
  let id = $state<number | null>(null);
  let documentKind = $state<DocumentKind>('invoice');
  let status = $state<Document['status']>('draft');
  let number = $state<string | null>(null);
  let date = $state(today());
  let customerId = $state<number | null>(null);
  let priceLevelId = $state(0);
  let discount = $state(0);
  let note = $state('');
  let paid = $state(0);
  let lines = $state<Line[]>([]);
  let canonical = $state<Document | null>(null);
  let linked = $state(false);
  let source = $state<number | null>(null);
  let levels = $state<Level[]>([]);
  let loading = $state(false);
  let pending = $state(false);
  let loaded = $state(false);
  let error = $state('');
  let baseline = $state('');
  let form = $state<HTMLFormElement>();
  let revision = 0;
  let lineKey = -1;
  let productQuery = $state('');
  let products = $state<Product[]>([]);
  let categories = $state<CategoryInfo[]>([]);
  let attributes = $state<Attribute[]>([]);
  let formulaProduct = $state<Product | null>(null);
  let formulaOpen = $state(false);
  let productTotal = $state(0);
  let productOffset = $state(0);
  let productLoading = $state(false);
  let productError = $state('');
  let searchedProducts = $state(false);
  let productSearch = '';
  let productRevision = 0;
  let customerQuery = $state('');
  let customers = $state<Customer[]>([]);
  let customerTotal = $state(0);
  let customerOffset = $state(0);
  let customerLoading = $state(false);
  let customerError = $state('');
  let customerSearch = '';
  let customerRevision = 0;
  const pickerLimit = 20;
  let confirmOpen = $state(false);
  let confirmAction = $state<'validate' | 'delete' | 'cancel' | 'leave'>('validate');
  let reason = $state('');
  let paymentOpen = $state(false);
  let paymentAmount = $state(0);
  let paymentMethod = $state('cash');
  let paymentSession = $state<number | null>(null);
  let paymentError = $state('');
  let registers = $state<Register[]>([]);
  const busy = $derived(loading || pending);
  const maySave = $derived(documentKind === 'receipt' ? can('stock.receive') : can('documents.create'));
  const editable = $derived(loaded && status === 'draft' && documentKind !== 'ticket' && maySave);
  const commercialEditable = $derived(editable && !linked);
  const mayValidate = $derived(loaded && status === 'draft' && (documentKind === 'receipt' ? can('stock.receive') : can('documents.validate')));
  const dirty = $derived(loaded && fingerprint() !== baseline);
  const due = $derived(canonical ? Math.max(0, canonical.totalTtc - paid) : 0);
  const mayPay = $derived(status === 'validated' && documentKind !== 'receipt' && (documentKind !== 'credit' || linked) && can('documents.create') && due > 0);
  const confirmTitle = $derived(t(confirmAction === 'validate' ? 'documents.validateConfirm' : confirmAction === 'delete' ? 'common.confirmDelete' : confirmAction === 'cancel' ? 'documents.cancelConfirm' : 'common.unsavedChanges'));

  function fingerprint() {
    return JSON.stringify({ date, customerId, priceLevelId, discount, note, lines: lines.map(line => [line.productId, line.qty, line.unitPrice, line.taxRate, line.discount, line.detail ?? '']) });
  }

  onMount(() => {
    const release = setNavigationGuard(() => !busy && (!dirty || window.confirm(t('common.unsavedChanges'))));
    function beforeUnload(event: BeforeUnloadEvent) {
      if (busy || dirty) { event.preventDefault(); event.returnValue = ''; }
    }
    window.addEventListener('beforeunload', beforeUnload);
    return () => { release(); window.removeEventListener('beforeunload', beforeUnload); };
  });

  const totals = $derived.by(() => {
    try {
      if ((status !== 'draft' || linked) && canonical) return { ht: canonical.totalHt, tax: canonical.totalTax, ttc: canonical.totalTtc, rows: canonical.lines.map(line => ({ ht: line.totalHt, tax: line.totalTax, ttc: line.totalTtc })), error: '' };
      if (!Number.isSafeInteger(discount) || discount < 0 || discount > 10000) throw new Error('errors.invalid');
      const base = lines.map(line => lineTotals(line.unitPrice, line.qty, line.taxRate, line.discount));
      const gross = integer(base.reduce((sum, line) => sum + BigInt(line.ttc), 0n));
      const target = roundDiv(BigInt(gross) * BigInt(10000 - discount), 10000n);
      let cumulative = 0n;
      let allocated = 0n;
      const rows = base.map((line, index) => {
        cumulative += BigInt(line.ttc);
        const next = gross === 0 ? 0n : roundDiv(target * cumulative, BigInt(gross));
        const ttc = next - allocated;
        allocated = next;
        const ht = roundDiv(ttc * 10000n, BigInt(10000 + lines[index].taxRate));
        return { ht: integer(ht), tax: integer(ttc - ht), ttc: integer(ttc) };
      });
      return { ht: integer(rows.reduce((sum, line) => sum + BigInt(line.ht), 0n)), tax: integer(rows.reduce((sum, line) => sum + BigInt(line.tax), 0n)), ttc: integer(target), rows, error: '' };
    } catch (cause) { return { ht: 0, tax: 0, ttc: 0, rows: [], error: formatError(cause) }; }
  });

  function adopt(document: Document) {
    canonical = document;
    id = document.id;
    documentKind = document.kind;
    status = document.status;
    number = document.number;
    date = document.date;
    customerId = document.customerId;
    priceLevelId = document.priceLevelId;
    discount = document.discount;
    paid = document.paid;
    note = document.note;
    lines = document.lines.map(line => ({ ...line }));
    baseline = fingerprint();
  }

  async function initialize(selectedId: number | null, selectedKind: DocumentKind, selectedSource: number | null | undefined) {
    const request = ++revision;
    loading = true;
    loaded = false;
    error = '';
    id = selectedId;
    documentKind = selectedKind;
    canonical = null;
    source = selectedSource ?? null;
    linked = false;
    try {
      const [priceLevels, document, nextCategories, nextAttributes] = await Promise.all([
        execute<Level[]>('list_price_levels'),
        selectedId === null ? Promise.resolve(null) : execute<Document>('get_document', { id: selectedId }),
        execute<CategoryInfo[]>('list_categories').catch(() => []), listAttributes().catch(() => []),
      ]);
      if (request !== revision) return;
      levels = priceLevels; categories = nextCategories; attributes = nextAttributes;
      if (document) {
        linked = ['invoice', 'credit'].includes(document.kind) && selectedSource !== null;
        adopt(document);
      } else {
        documentKind = selectedKind;
        status = 'draft'; number = null; date = today(); customerId = null;
        priceLevelId = priceLevels.find(level => level.isDefault)?.id ?? priceLevels[0]?.id ?? 0;
        discount = 0; note = ''; paid = 0; lines = [];
        baseline = fingerprint();
      }
      loaded = true;
    } catch (cause) { if (request === revision) error = formatError(cause); }
    finally { if (request === revision) loading = false; }
  }

  $effect(() => {
    const selectedId = documentId;
    const selectedKind = kind;
    const selectedSource = sourceDocumentId;
    untrack(() => { void initialize(selectedId, selectedKind, selectedSource); });
    return () => { revision++; productRevision++; customerRevision++; };
  });

  async function searchProducts(offset = 0, apply = false) {
    if (!commercialEditable || busy) return;
    if (apply) productSearch = productQuery;
    const request = ++productRevision;
    productLoading = true; productError = '';
    try {
      const result = await execute<{ rows: Product[]; total: number }>('search_products', { query: productSearch, limit: pickerLimit, offset, sellable: true });
      if (request !== productRevision) return;
      products = result.rows; productTotal = result.total; productOffset = offset; searchedProducts = true;
    } catch (cause) { if (request === productRevision) productError = formatError(cause); }
    finally { if (request === productRevision) productLoading = false; }
  }

  function productPrice(product: Product) { return documentKind === 'receipt' ? product.cost : product.prices.find(price => price.priceLevelId === priceLevelId)?.price; }
  function addProduct(product: Product, computed?: { qty: number; detail: string }) {
    if (!commercialEditable || busy || lines.length >= 1000) return;
    const price = productPrice(product);
    if (price === undefined) { productError = `${t('documents.unitPrice')}: ${t('common.required')}`; return; }
    // Products sold by a formula (length, volume…) first ask for the pieces and sizes.
    if (!computed && formulaOf(product, categories)) { formulaProduct = product; formulaOpen = true; return; }
    lines.push({ id: lineKey--, productId: product.id, sku: product.sku, name: product.name, unit: product.unit, qty: computed?.qty ?? 1000, unitPrice: price, taxRate: product.taxRate, discount: 0, totalHt: 0, totalTax: 0, totalTtc: 0, ...(computed?.detail ? { detail: computed.detail } : {}) });
  }

  async function searchCustomers(offset = 0, apply = false) {
    if (!commercialEditable || busy) return;
    if (apply) customerSearch = customerQuery;
    const request = ++customerRevision;
    customerLoading = true; customerError = '';
    try {
      const result = await execute<{ rows: Customer[]; total: number }>('list_customers', { query: customerSearch, limit: pickerLimit, offset });
      if (request !== customerRevision) return;
      customers = result.rows; customerTotal = result.total; customerOffset = offset;
    } catch (cause) { if (request === customerRevision) customerError = formatError(cause); }
    finally { if (request === customerRevision) customerLoading = false; }
  }

  async function persist() {
    if (!editable || (!dirty && id !== null)) return id;
    if (!lines.length) throw new Error('errors.emptyDocument');
    if (totals.error || !priceLevelId) throw new Error('errors.invalid');
    const result = await execute<{ id: number }>('save_document', {
      id, kind: documentKind, date, customerId, priceLevelId, discount, note,
      lines: lines.map(line => ({ productId: line.productId, qty: line.qty, unitPrice: line.unitPrice, taxRate: line.taxRate, discount: line.discount, detail: line.detail || null })),
    });
    const snapshot: Document = {
      id: result.id, kind: documentKind, status, number, date, customerId, priceLevelId, discount, note, paid,
      totalHt: totals.ht, totalTax: totals.tax, totalTtc: totals.ttc,
      lines: lines.map((line, index) => ({ ...line, totalHt: totals.rows[index].ht, totalTax: totals.rows[index].tax, totalTtc: totals.rows[index].ttc })),
    };
    adopt(snapshot);
    toast('common.saved');
    onsaved?.(result.id);
    if (can('documents.view')) adopt(await execute<Document>('get_document', { id: result.id }));
    return result.id;
  }

  async function save() {
    if (busy || !editable || !form?.reportValidity()) return;
    pending = true; error = '';
    try { await persist(); } catch (cause) { error = formatError(cause); }
    finally { pending = false; }
  }

  function ask(action: typeof confirmAction) {
    if (busy) return;
    if (action === 'validate' && !form?.reportValidity()) return;
    if (action === 'leave' && !dirty) { onclose?.(); return; }
    confirmAction = action; reason = ''; confirmOpen = true;
  }

  async function confirm() {
    if (busy) return;
    if (confirmAction === 'leave') { confirmOpen = false; onclose?.(); return; }
    pending = true; error = '';
    try {
      if (confirmAction === 'validate') {
        const savedId = await persist();
        if (savedId === null) throw new Error('errors.emptyDocument');
        const result = await execute<{ number: string }>('validate_document', { id: savedId });
        status = 'validated'; number = result.number;
        if (canonical) canonical = { ...canonical, status, number };
        toast('common.success');
        onsaved?.(savedId);
        if (can('documents.view')) adopt(await execute<Document>('get_document', { id: savedId }));
      } else if (confirmAction === 'delete' && id !== null) {
        await execute('delete_draft', { id });
        loaded = false;
        toast('common.deleted');
        if (ondeleted) ondeleted(); else onclose?.();
      } else if (confirmAction === 'cancel' && id !== null) {
        await execute('cancel_document', { id, reason: reason.trim() });
        status = 'cancelled';
        if (canonical) canonical = { ...canonical, status };
        toast('common.success');
        onsaved?.(id);
      }
    } catch (cause) { error = formatError(cause); }
    finally { pending = false; confirmOpen = false; }
  }

  async function convert(to: 'invoice' | 'credit') {
    if (busy || id === null || status !== 'validated' || !can('documents.create')) return;
    pending = true; error = '';
    try {
      const previousId = id;
      const result = await execute<{ id: number }>('convert_document', { id, to });
      source = previousId; linked = true; id = result.id;
      loaded = false;
      toast('common.saved');
      onsaved?.(result.id);
      adopt(await execute<Document>('get_document', { id: result.id }));
      loaded = true;
    } catch (cause) { error = formatError(cause); }
    finally { pending = false; }
  }

  async function printDocument() {
    if (busy || id === null || dirty || !can('documents.view')) return;
    pending = true; error = '';
    try {
      await printStored(id, documentKind, locale.code);
    } catch (cause) { error = formatError(cause); }
    finally { pending = false; }
  }

  async function openPayment() {
    if (busy || !mayPay) return;
    paymentAmount = due; paymentMethod = 'cash'; paymentSession = null; paymentError = '';
    pending = true;
    try {
      registers = (await execute<Register[]>('list_registers')).filter(register => register.openSession && (autoRegister() || register.openSession.userId === session.user?.userId || can('registers.manage')));
      paymentSession = drawerSessionId();
      paymentOpen = true;
    }
    catch (cause) { error = formatError(cause); }
    finally { pending = false; }
  }

  async function pay() {
    if (busy || !mayPay || id === null) return;
    pending = true; paymentError = '';
    try {
      const result = await execute<{ paid: number }>('add_payment', { documentId: id, amount: paymentAmount, method: paymentMethod, sessionId: paymentSession });
      paid = result.paid;
      if (canonical) canonical = { ...canonical, paid };
      paymentOpen = false;
      toast('common.saved');
      onsaved?.(id);
    } catch (cause) { paymentError = formatError(cause); }
    finally { pending = false; }
  }
</script>

<section class="page" aria-busy={busy}>
  <header class="page-header">
    <div class="button-group"><button type="button" class="icon-button" title={t('common.back')} aria-label={t('common.back')} disabled={busy} onclick={() => ask('leave')}><ArrowLeft size={18} /></button><h1>{t(id === null ? 'documents.new' : `documents.${documentKind}`)}{number ? ` · ${number}` : ''}</h1></div>
    {#if loaded}<span class={`status ${status}`}>{t(`documents.${status}`)}</span>{/if}
  </header>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>{/if}
  {#if !loaded && !loading}<button disabled={pending} onclick={() => initialize(id, documentKind, source)}>{t('common.retry')}</button>{/if}
  {#if loaded}
    {#if status !== 'draft'}<p class="alert">{t('errors.immutable')}</p>{/if}
    {#if dirty}<p role="status">{t('common.unsavedChanges')}</p>{/if}
    <form bind:this={form} onsubmit={(event) => { event.preventDefault(); void save(); }}>
      <fieldset disabled={busy}>
        <div class="form-grid">
          <label class="field">{t('documents.kind')}<select bind:value={documentKind} disabled={id !== null || !editable} required>{#each ['ticket', 'delivery', 'invoice', 'credit', 'receipt'] as item}{#if item === documentKind || (item !== 'ticket' && (item === 'receipt' ? can('stock.receive') : can('documents.create')))}<option value={item}>{t(`documents.${item}`)}</option>{/if}{/each}</select></label>
          <label class="field">{t('documents.date')}<DateInput bind:value={date} required disabled={!editable} /></label>
          <div class="field">
            <label for="document-customer">{t('documents.customer')}</label>
            <select id="document-customer" bind:value={customerId} disabled={!commercialEditable}>
              <option value={null}>{t('pos.walkIn')}</option>
              {#if customerId !== null && !customers.some(customer => customer.id === customerId)}<option value={customerId}>{t('common.reference')}: {customerId}</option>{/if}
              {#each customers as customer}<option value={customer.id} disabled={!customer.active}>{customer.name}{customer.active ? '' : ` (${t('common.inactive')})`}</option>{/each}
            </select>
            {#if commercialEditable}
              <div class="button-group picker-search"><input aria-label={t('documents.customer')} bind:value={customerQuery} onkeydown={(event) => { if (event.key === 'Enter') { event.preventDefault(); void searchCustomers(0, true); } }} /><button type="button" class="icon-button" title={t('common.search')} aria-label={t('common.search')} disabled={customerLoading} onclick={() => searchCustomers(0, true)}><Search size={18} /></button></div>
              {#if customerError}<span class="field-error" role="alert">{customerError}</span>{/if}
              {#if customerLoading}<span role="status">{t('common.loading')}</span>{/if}
              {#if customerTotal > pickerLimit}<div class="button-group"><button type="button" class="row-action" aria-label={t('common.previous')} title={t('common.previous')} disabled={customerLoading || customerOffset === 0} onclick={() => searchCustomers(customerOffset - pickerLimit)}><ChevronLeft size={18} />{t('common.previous')}</button><span>{t('common.results', { count: customerTotal })}</span><button type="button" class="row-action" aria-label={t('common.next')} title={t('common.next')} disabled={customerLoading || customerOffset + pickerLimit >= customerTotal} onclick={() => searchCustomers(customerOffset + pickerLimit)}><ChevronRight size={18} /></button></div>{/if}
            {/if}
          </div>
          <label class="field">{t('pos.priceLevel')}<select bind:value={priceLevelId} required disabled={!commercialEditable}>{#each levels as level}<option value={level.id}>{level.name}</option>{/each}</select></label>
          <FixedInput label={t('documents.discount')} bind:value={discount} min={0} max={10000} disabled={!commercialEditable} />
          {#if source !== null}<p>{t('documents.source')}: {source}</p>{/if}
        </div>
      </fieldset>
      {#if commercialEditable}
        <fieldset disabled={busy}><legend>{t('documents.addLine')}</legend>
          <div class="toolbar"><label class="field search">{t('pos.search')}<input bind:value={productQuery} onkeydown={(event) => { if (event.key === 'Enter') { event.preventDefault(); void searchProducts(0, true); } }} /></label><button type="button" disabled={productLoading} onclick={() => searchProducts(0, true)}><Search size={18} />{t('common.search')}</button></div>
          {#if productError}<p class="alert error" role="alert">{productError}</p>{/if}
          {#if productLoading}<p role="status">{t('common.loading')}</p>{/if}
          {#if searchedProducts}
            <div class="table-wrap"><table><thead><tr><th>{t('documents.sku')}</th><th>{t('documents.label')}</th><th class="numeric">{t('documents.unitPrice')}</th><th>{t('common.actions')}</th></tr></thead><tbody>
              {#each products as product (product.id)}{@const price = productPrice(product)}<tr><td>{product.sku}</td><td>{product.name}</td><td class="numeric">{price === undefined ? t('common.required') : group(fixed(price))}</td><td><button type="button" class="icon-button" title={t('common.add')} aria-label={`${t('common.add')} ${product.name}`} disabled={price === undefined || lines.length >= 1000} onclick={() => addProduct(product)}><Plus size={18} /></button></td></tr>{:else}<tr><td colspan="4" class="empty-state">{t('pos.noResults')}</td></tr>{/each}
            </tbody></table></div>
            <div class="pagination"><span>{t('common.results', { count: productTotal })}</span><div class="button-group"><button type="button" class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={productLoading || productOffset === 0} onclick={() => searchProducts(productOffset - pickerLimit)}><ChevronLeft size={18} />{t('common.previous')}</button><button type="button" class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={productLoading || productOffset + pickerLimit >= productTotal} onclick={() => searchProducts(productOffset + pickerLimit)}><ChevronRight size={18} /></button></div></div>
          {/if}
        </fieldset>
      {/if}
      <h2>{t('documents.lines')}</h2>
      <div class="table-wrap"><table class="document-lines"><thead><tr><th>{t('documents.label')}</th><th>{t('documents.qty')}</th><th>{t('documents.unitPrice')}</th><th>{t('documents.discount')}</th><th class="numeric">{t('documents.tax')}</th><th class="numeric">{t('documents.totalTtc')}</th><th>{t('common.actions')}</th></tr></thead><tbody>
        {#each lines as line, index (line.id)}<tr><td>{line.name}{#if line.detail} <em>{line.detail}</em>{/if}<br /><small>{line.sku} · {line.unit}</small></td><td><QtyInput bind:value={line.qty} min={1} disabled={busy || !commercialEditable} aria-label={`${t('documents.qty')} ${line.name}`} /></td><td><MoneyInput bind:value={line.unitPrice} decimals={currencyDecimals} min={0} disabled={busy || !commercialEditable} aria-label={`${t('documents.unitPrice')} ${line.name}`} /></td><td><FixedInput bind:value={line.discount} min={0} max={10000} disabled={busy || !commercialEditable} aria-label={`${t('documents.discount')} ${line.name}`} /></td><td class="numeric">{group(fixed(line.taxRate, 2))}%</td><td class="numeric">{totals.error ? t('common.error') : group(fixed(totals.rows[index]?.ttc ?? 0))}</td><td><button type="button" class="row-action danger-action danger" title={t('common.delete')} aria-label={`${t('common.delete')} ${line.name}`} disabled={busy || !commercialEditable} onclick={() => lines = lines.filter(item => item.id !== line.id)}><Trash2 size={18} />{t('common.delete')}</button></td></tr>
        {:else}<tr><td colspan="7" class="empty-state">{t('errors.emptyDocument')}</td></tr>{/each}
      </tbody></table></div>
      {#if totals.error}<p class="alert error" role="alert">{totals.error}</p>{:else}
        <div class="summary-strip" aria-live="polite"><div class="summary-item">{t('documents.totalHt')}<strong>{group(fixed(totals.ht))}</strong></div><div class="summary-item">{t('documents.totalTax')}<strong>{group(fixed(totals.tax))}</strong></div><div class="summary-item">{t('documents.totalTtc')}<strong>{group(fixed(totals.ttc))}</strong></div><div class="summary-item">{t('documents.paid')}<strong>{group(fixed(paid))}</strong></div><div class="summary-item">{t('documents.due')}<strong>{group(fixed(integer(BigInt(totals.ttc) - BigInt(paid))))}</strong></div></div>
      {/if}
      <label class="field">{t('documents.notes')}<textarea bind:value={note} maxlength="10000" disabled={busy || !editable}></textarea></label>
      <div class="toolbar section">
        {#if editable}<button type="submit" disabled={busy || !lines.length || !!totals.error || (!dirty && id !== null)}><Save size={18} />{t(pending ? 'common.saving' : 'common.save')}</button>{/if}
        {#if mayValidate}<button type="button" disabled={busy || !lines.length || !!totals.error} onclick={() => ask('validate')}><Check size={18} />{t('documents.validate')}</button>{/if}
        {#if id !== null && status === 'draft' && maySave}<button type="button" class="danger" disabled={busy} onclick={() => ask('delete')}><Trash2 size={18} />{t('documents.deleteDraft')}</button>{/if}
        {#if id !== null}<button type="button" disabled={busy || dirty || !can('documents.view')} onclick={printDocument}><Printer size={18} />{t('documents.print')}</button>{/if}
        {#if status === 'validated' && can('documents.cancel')}<button type="button" class="danger" disabled={busy} onclick={() => ask('cancel')}><Ban size={18} />{t('documents.cancel')}</button>{/if}
        {#if status === 'validated' && can('documents.create') && can('documents.view')}
          {#if ['ticket', 'delivery'].includes(documentKind)}<button type="button" disabled={busy} onclick={() => convert('invoice')}><ArrowRightLeft size={18} />{t('documents.convertTo')} {t('documents.invoice')}</button>{/if}
          {#if ['ticket', 'invoice'].includes(documentKind)}<button type="button" disabled={busy} onclick={() => convert('credit')}><ArrowRightLeft size={18} />{t('documents.convertTo')} {t('documents.credit')}</button>{/if}
        {/if}
        {#if mayPay}<button type="button" disabled={busy} onclick={openPayment}><CreditCard size={18} />{t('documents.addPayment')}</button>{/if}
      </div>
    </form>
  {/if}
</section>

<Dialog bind:open={confirmOpen} title={confirmTitle} busy={pending}>
  <form onsubmit={(event) => { event.preventDefault(); void confirm(); }}>
    {#if confirmAction === 'cancel'}<label class="field">{t('documents.cancelReason')}<textarea bind:value={reason} required maxlength="2000" disabled={pending}></textarea></label>{/if}
    <div class="dialog-footer"><button type="button" disabled={pending} onclick={() => confirmOpen = false}>{t('common.cancel')}</button><button type="submit" disabled={pending || (confirmAction === 'cancel' && !reason.trim())}><Check size={18} />{t(pending ? 'common.saving' : 'common.confirm')}</button></div>
  </form>
</Dialog>

<FormulaQtyDialog bind:open={formulaOpen} product={formulaProduct} formula={formulaProduct ? formulaOf(formulaProduct, categories) : ''} {attributes} onconfirm={computed => { if (formulaProduct) addProduct(formulaProduct, computed); }} />

<Dialog bind:open={paymentOpen} title={t('documents.addPayment')} busy={pending}>
  <form onsubmit={(event) => { event.preventDefault(); void pay(); }}>
    {#if paymentError}<p class="alert error" role="alert">{paymentError}</p>{/if}
    <fieldset disabled={pending} class="form-grid">
      <MoneyInput label={t('documents.paymentAmount')} bind:value={paymentAmount} decimals={currencyDecimals} min={1} max={due} />
      <label class="field">{t('documents.paymentMethod')}<select bind:value={paymentMethod}>{#each ['cash', 'card', 'transfer', 'cheque', 'other'] as method}<option value={method}>{t(`pos.${method}`)}</option>{/each}</select></label>
      <label class="field full">{t('registers.session')} ({t('common.optional')})<select bind:value={paymentSession}><option value={null}>{t('common.none')}</option>{#each registers as register}{#if register.openSession}<option value={register.openSession.id}>{register.name} · {register.openSession.id}</option>{/if}{/each}</select></label>
    </fieldset>
    <div class="dialog-footer"><button type="button" disabled={pending} onclick={() => paymentOpen = false}>{t('common.cancel')}</button><button type="submit" disabled={pending || paymentAmount <= 0 || paymentAmount > due}><CreditCard size={18} />{t(pending ? 'common.saving' : 'documents.addPayment')}</button></div>
  </form>
</Dialog>

<style>
  .picker-search { flex-wrap: nowrap; }
  .picker-search input { flex: 1; min-width: 0; }
  .document-lines { min-width: 780px; }
  .document-lines td:nth-child(2), .document-lines td:nth-child(3), .document-lines td:nth-child(4) { min-width: 120px; }
  h1 { overflow-wrap: anywhere; }
</style>