<script lang="ts">
  import DateInput from '../lib/ui/DateInput.svelte';
  import { date as formatDate, group, quantity } from '../lib/format';
  import { printDocument as printStored } from '../lib/printing';
  import { onMount, untrack } from 'svelte';
  import { ArrowLeft, Save, Check, Trash2, Plus, Search, Printer, Ban, ArrowRightLeft, CreditCard, ChevronLeft, ChevronRight, X, User, Lock, PackageOpen } from 'lucide-svelte';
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
  import { listAttributes, salePlan, type Attribute, type CategoryInfo } from '../lib/catalog/catalog';

  let { documentId = null, kind = 'invoice', sourceDocumentId, onclose, onsaved, ondeleted }: {
    documentId?: number | null; kind?: DocumentKind; sourceDocumentId?: number | null;
    onclose?: () => void; onsaved?: (id: number) => void; ondeleted?: () => void;
  } = $props();
  interface Line { id: number; productId: number; sku: string; name: string; unit: string; qty: number; unitPrice: number; taxRate: number; discount: number; totalHt: number; totalTax: number; totalTtc: number; detail?: string; measure?: number }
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
  let customerName = $state('');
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
    return JSON.stringify({ date, customerId, priceLevelId, discount, note, lines: lines.map(line => [line.productId, line.qty, line.unitPrice, line.taxRate, line.discount, line.detail ?? '', line.measure ?? 0]) });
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
      const base = lines.map(line => lineTotals(line.unitPrice, line.qty, line.taxRate, line.discount, line.measure));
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

  function chooseCustomer(customer: Customer | null) {
    customerId = customer?.id ?? null; customerName = customer?.name ?? '';
    customerQuery = ''; customers = []; customerTotal = 0; customerRevision++; customerLoading = false;
  }
  async function loadCustomerName(selected: number | null) {
    if (selected === null) { customerName = ''; return; }
    const name = await execute<{ name: string }>('get_customer', { id: selected }).then(customer => customer.name).catch(() => '');
    if (selected === customerId) customerName = name;
  }
  function typeCustomer() {
    if (customerQuery.trim()) void searchCustomers(0, true);
    else { customerRevision++; customers = []; customerTotal = 0; customerLoading = false; }
  }
  function typeProduct() {
    if (productQuery.trim()) void searchProducts(0, true);
    else { productRevision++; searchedProducts = false; products = []; productLoading = false; }
  }
  const lineCount = $derived(lines.length);

  function adopt(document: Document) {
    canonical = document;
    id = document.id;
    documentKind = document.kind;
    status = document.status;
    number = document.number;
    date = document.date;
    customerId = document.customerId;
    void loadCustomerName(document.customerId);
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
        status = 'draft'; number = null; date = today(); customerId = null; customerName = '';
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
  function addProduct(product: Product, computed?: { qty: number; detail: string; measure?: number }) {
    if (!commercialEditable || busy || lines.length >= 1000) return;
    const price = productPrice(product);
    if (price === undefined) { productError = `${t('documents.unitPrice')}: ${t('common.required')}`; return; }
    // Products sold by length, area or volume, or with counter attributes, first ask for the pieces and values.
    if (!computed && salePlan(product, categories, attributes)) { formulaProduct = product; formulaOpen = true; return; }
    lines.push({ id: lineKey--, productId: product.id, sku: product.sku, name: product.name, unit: product.unit, qty: computed?.qty ?? 1000, unitPrice: price, taxRate: product.taxRate, discount: 0, totalHt: 0, totalTax: 0, totalTtc: 0, measure: computed?.measure ?? 0, ...(computed?.detail ? { detail: computed.detail } : {}) });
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
      lines: lines.map(line => ({ productId: line.productId, qty: line.qty, unitPrice: line.unitPrice, taxRate: line.taxRate, discount: line.discount, detail: line.detail || null, measure: line.measure ?? 0 })),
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
      if (!session.noRegisters) registers = (await execute<Register[]>('list_registers')).filter(register => register.openSession && (autoRegister() || register.openSession.userId === session.user?.userId || can('registers.manage')));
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
  <header class="doc-header">
    <button type="button" class="icon-button" title={t('common.back')} aria-label={t('common.back')} disabled={busy} onclick={() => ask('leave')}><ArrowLeft size={18} /></button>
    <div class="doc-title">
      <h1>{t(id === null ? 'documents.new' : `documents.${documentKind}`)}{number ? ` · ${number}` : ''}</h1>
      {#if loaded}<p class="muted">{id === null ? t(`documents.${documentKind}`) : formatDate(date)}{source !== null ? ` · ${t('documents.source')}: ${source}` : ''}</p>{/if}
    </div>
    {#if loaded}
      {#if dirty}<span class="badge warning" role="status">{t('common.unsavedChanges')}</span>{/if}
      <span class={`status ${status}`}>{t(`documents.${status}`)}</span>
    {/if}
  </header>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>{/if}
  {#if !loaded && !loading}<button disabled={pending} onclick={() => initialize(id, documentKind, source)}>{t('common.retry')}</button>{/if}
  {#if loaded}
    {#if status !== 'draft'}<p class="alert locked"><Lock size={17} /><span>{t('errors.immutable')}</span></p>{/if}
    <form bind:this={form} class="doc-layout" onsubmit={(event) => { event.preventDefault(); void save(); }}>
      <div class="doc-main">
        {#if commercialEditable}
          <fieldset class="card block" disabled={busy}><legend class="sr-only">{t('documents.addLine')}</legend>
            <div class="search-field"><Search size={18} /><input aria-label={t('pos.search')} placeholder={t('documents.addLine')} bind:value={productQuery} oninput={typeProduct} autocomplete="off" onkeydown={(event) => { if (event.key === 'Enter') { event.preventDefault(); void searchProducts(0, true); } if (event.key === 'Escape') { productQuery = ''; typeProduct(); } }} />
              {#if searchedProducts}<button type="button" class="icon-button ghost" title={t('common.close')} aria-label={t('common.close')} onclick={() => { productQuery = ''; typeProduct(); }}><X size={16} /></button>{/if}
            </div>
            {#if productError}<p class="alert error" role="alert">{productError}</p>{/if}
            {#if productLoading}<p role="status" class="muted">{t('common.loading')}</p>{/if}
            {#if searchedProducts}
              <ul class="results">
                {#each products as product (product.id)}{@const price = productPrice(product)}
                  <li><button type="button" aria-label={`${t('common.add')} ${product.name}`} disabled={price === undefined || lines.length >= 1000} onclick={() => addProduct(product)}>
                    <span class="result-name"><strong>{product.name}</strong><small>{product.sku}</small></span>
                    <span class="result-price">{price === undefined ? t('common.required') : group(fixed(price))}</span><Plus size={18} />
                  </button></li>
                {:else}<li class="muted empty">{t('pos.noResults')}</li>{/each}
              </ul>
              {#if productTotal > pickerLimit}<div class="pagination"><span>{t('common.results', { count: productTotal })}</span><div class="button-group"><button type="button" class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={productLoading || productOffset === 0} onclick={() => searchProducts(productOffset - pickerLimit)}><ChevronLeft size={18} />{t('common.previous')}</button><button type="button" class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={productLoading || productOffset + pickerLimit >= productTotal} onclick={() => searchProducts(productOffset + pickerLimit)}><ChevronRight size={18} /></button></div></div>{/if}
            {/if}
          </fieldset>
        {/if}
        <div class="card block">
          <h2>{t('documents.lines')} <span class="badge">{lineCount}</span></h2>
          <div class="table-wrap"><table class="document-lines" class:editing={commercialEditable}>
            <thead><tr><th>{t('documents.label')}</th><th class="numeric">{t('documents.qty')}</th><th class="numeric">{t('documents.unitPrice')}</th><th class="numeric">{t('documents.discount')}</th><th class="numeric">{t('documents.tax')}</th><th class="numeric">{t('documents.totalTtc')}</th>{#if commercialEditable}<th><span class="sr-only">{t('common.actions')}</span></th>{/if}</tr></thead>
            <tbody>
              {#each lines as line, index (line.id)}<tr>
                <td><strong>{line.name}</strong>{#if line.detail} <span class="muted">{line.detail}</span>{/if}<small class="sku">{line.sku}{line.measure ? '' : ` · ${line.unit}`}</small></td>
                {#if commercialEditable}
                  <td class="numeric"><QtyInput bind:value={line.qty} min={line.measure ? 1000 : 1} disabled={busy} aria-label={`${t('documents.qty')} ${line.name}`} /></td>
                  <td class="numeric"><MoneyInput bind:value={line.unitPrice} decimals={currencyDecimals} min={0} disabled={busy} aria-label={`${t('documents.unitPrice')} ${line.name}`} /></td>
                  <td class="numeric"><FixedInput bind:value={line.discount} min={0} max={10000} disabled={busy} aria-label={`${t('documents.discount')} ${line.name}`} /></td>
                {:else}
                  <td class="numeric">{quantity(line.qty)}</td><td class="numeric">{group(fixed(line.unitPrice))}</td><td class="numeric">{line.discount ? `${group(fixed(line.discount, 2))}%` : '—'}</td>
                {/if}
                <td class="numeric">{group(fixed(line.taxRate, 2))}%</td>
                <td class="numeric"><strong>{totals.error ? t('common.error') : group(fixed(totals.rows[index]?.ttc ?? 0))}</strong></td>
                {#if commercialEditable}<td><button type="button" class="icon-button ghost danger-action" title={t('common.delete')} aria-label={`${t('common.delete')} ${line.name}`} disabled={busy} onclick={() => lines = lines.filter(item => item.id !== line.id)}><Trash2 size={18} /></button></td>{/if}
              </tr>
              {:else}<tr><td colspan={commercialEditable ? 7 : 6} class="empty-state"><PackageOpen size={32} /><p>{t('errors.emptyDocument')}</p></td></tr>{/each}
            </tbody>
          </table></div>
        </div>
        <div class="card block"><label class="field">{t('documents.notes')}<textarea bind:value={note} rows="3" maxlength="10000" disabled={busy || !editable}></textarea></label></div>
      </div>

      <aside class="doc-side">
        <fieldset class="card block" disabled={busy}><legend class="sr-only">{t('documents.details')}</legend>
          <h2>{t('documents.details')}</h2>
          {#if editable}
            {#if id === null}<label class="field">{t('documents.kind')}<select bind:value={documentKind} required>{#each ['ticket', 'delivery', 'invoice', 'credit', 'receipt'] as item}{#if item === documentKind || (item !== 'ticket' && (item === 'receipt' ? can('stock.receive') : can('documents.create')))}<option value={item}>{t(`documents.${item}`)}</option>{/if}{/each}</select></label>{/if}
            <label class="field">{t('documents.date')}<DateInput bind:value={date} required /></label>
          {/if}
          <div class="field">
            <span class="field-label">{t('documents.customer')}</span>
            <div class="customer-chip"><User size={17} /><strong>{customerId === null ? t('pos.walkIn') : customerName || `${t('common.reference')}: ${customerId}`}</strong>
              {#if commercialEditable && customerId !== null}<button type="button" class="icon-button ghost" title={t('documents.clearCustomer')} aria-label={t('documents.clearCustomer')} onclick={() => chooseCustomer(null)}><X size={16} /></button>{/if}
            </div>
            {#if commercialEditable}
              <div class="search-field"><Search size={17} /><input aria-label={t('documents.customer')} placeholder={t('common.search')} bind:value={customerQuery} oninput={typeCustomer} autocomplete="off" onkeydown={(event) => { if (event.key === 'Enter') { event.preventDefault(); typeCustomer(); } if (event.key === 'Escape') { customerQuery = ''; typeCustomer(); } }} /></div>
              {#if customerError}<span class="field-error" role="alert">{customerError}</span>{/if}
              {#if customerLoading}<span role="status" class="muted">{t('common.loading')}</span>{/if}
              {#if customerQuery.trim() && !customerLoading}
                <ul class="results">
                  {#each customers as customer (customer.id)}<li><button type="button" disabled={!customer.active} onclick={() => chooseCustomer(customer)}><span class="result-name"><strong>{customer.name}</strong>{#if !customer.active}<small>{t('common.inactive')}</small>{/if}</span></button></li>
                  {:else}<li class="muted empty">{t('pos.noResults')}</li>{/each}
                </ul>
                {#if customerTotal > customers.length}<span class="field-help">{t('common.results', { count: customerTotal })}</span>{/if}
              {/if}
            {/if}
          </div>
          {#if commercialEditable}
            <label class="field">{t('pos.priceLevel')}<select bind:value={priceLevelId} required>{#each levels as level}<option value={level.id}>{level.name}</option>{/each}</select></label>
            <FixedInput label={t('documents.discount')} bind:value={discount} min={0} max={10000} />
          {:else}
            <dl class="facts">
              {#if !editable}<div><dt>{t('documents.date')}</dt><dd>{formatDate(date)}</dd></div>{/if}
              <div><dt>{t('pos.priceLevel')}</dt><dd>{levels.find(level => level.id === priceLevelId)?.name ?? '—'}</dd></div>
              {#if discount}<div><dt>{t('documents.discount')}</dt><dd>{group(fixed(discount, 2))}%</dd></div>{/if}
            </dl>
          {/if}
        </fieldset>

        <div class="card block summary">
          {#if totals.error}<p class="alert error" role="alert">{totals.error}</p>{:else}
            <dl class="facts" aria-live="polite">
              <div><dt>{t('documents.totalHt')}</dt><dd>{group(fixed(totals.ht))}</dd></div>
              <div><dt>{t('documents.totalTax')}</dt><dd>{group(fixed(totals.tax))}</dd></div>
              <div class="grand"><dt>{t('documents.totalTtc')}</dt><dd>{group(fixed(totals.ttc))}</dd></div>
              {#if status === 'validated' && documentKind !== 'receipt'}
                <div><dt>{t('documents.paid')}</dt><dd>{group(fixed(paid))}</dd></div>
                <div class="due" class:settled={totals.ttc <= paid}><dt>{t('documents.due')}</dt><dd>{group(fixed(Math.max(0, totals.ttc - paid)))}</dd></div>
              {/if}
            </dl>
          {/if}
          <div class="actions-stack">
            {#if mayValidate}<button type="button" class="primary" disabled={busy || !lines.length || !!totals.error} onclick={() => ask('validate')}><Check size={18} />{t('documents.validate')}</button>{/if}
            {#if mayPay}<button type="button" class="primary" disabled={busy} onclick={openPayment}><CreditCard size={18} />{t('documents.addPayment')}</button>{/if}
            {#if editable}<button type="submit" class="secondary" disabled={busy || !lines.length || !!totals.error || (!dirty && id !== null)}><Save size={18} />{t(pending ? 'common.saving' : 'common.save')}</button>{/if}
            {#if id !== null}<button type="button" disabled={busy || dirty || !can('documents.view')} onclick={printDocument}><Printer size={18} />{t('documents.print')}</button>{/if}
            {#if status === 'validated' && can('documents.create') && can('documents.view')}
              {#if ['ticket', 'delivery'].includes(documentKind)}<button type="button" disabled={busy} onclick={() => convert('invoice')}><ArrowRightLeft size={18} />{t('documents.convertTo')} {t('documents.invoice')}</button>{/if}
              {#if ['ticket', 'invoice'].includes(documentKind)}<button type="button" disabled={busy} onclick={() => convert('credit')}><ArrowRightLeft size={18} />{t('documents.convertTo')} {t('documents.credit')}</button>{/if}
            {/if}
            {#if id !== null && status === 'draft' && maySave}<button type="button" class="ghost danger-action" disabled={busy} onclick={() => ask('delete')}><Trash2 size={18} />{t('documents.deleteDraft')}</button>{/if}
            {#if status === 'validated' && can('documents.cancel')}<button type="button" class="ghost danger-action" disabled={busy} onclick={() => ask('cancel')}><Ban size={18} />{t('documents.cancel')}</button>{/if}
          </div>
        </div>
      </aside>
    </form>
  {/if}
</section>

<Dialog bind:open={confirmOpen} title={confirmTitle} busy={pending}>
  <form onsubmit={(event) => { event.preventDefault(); void confirm(); }}>
    {#if confirmAction === 'cancel'}<label class="field">{t('documents.cancelReason')}<textarea bind:value={reason} required maxlength="2000" disabled={pending}></textarea></label>{/if}
    <div class="dialog-footer"><button type="button" disabled={pending} onclick={() => confirmOpen = false}>{t('common.cancel')}</button><button type="submit" disabled={pending || (confirmAction === 'cancel' && !reason.trim())}><Check size={18} />{t(pending ? 'common.saving' : 'common.confirm')}</button></div>
  </form>
</Dialog>

<FormulaQtyDialog bind:open={formulaOpen} product={formulaProduct} {categories} {attributes} onconfirm={computed => { if (formulaProduct) addProduct(formulaProduct, computed); }} />

<Dialog bind:open={paymentOpen} title={t('documents.addPayment')} busy={pending}>
  <form onsubmit={(event) => { event.preventDefault(); void pay(); }}>
    {#if paymentError}<p class="alert error" role="alert">{paymentError}</p>{/if}
    <fieldset disabled={pending} class="form-grid">
      <MoneyInput label={t('documents.paymentAmount')} bind:value={paymentAmount} decimals={currencyDecimals} min={1} max={due} />
      <label class="field">{t('documents.paymentMethod')}<select bind:value={paymentMethod}>{#each ['cash', 'card', 'transfer', 'cheque', 'other'] as method}<option value={method}>{t(`pos.${method}`)}</option>{/each}</select></label>
      {#if !session.noRegisters}<label class="field full">{t('registers.session')} ({t('common.optional')})<select bind:value={paymentSession}><option value={null}>{t('common.none')}</option>{#each registers as register}{#if register.openSession}<option value={register.openSession.id}>{register.name} · {register.openSession.id}</option>{/if}{/each}</select></label>{/if}
    </fieldset>
    <div class="dialog-footer"><button type="button" disabled={pending} onclick={() => paymentOpen = false}>{t('common.cancel')}</button><button type="submit" disabled={pending || paymentAmount <= 0 || paymentAmount > due}><CreditCard size={18} />{t(pending ? 'common.saving' : 'documents.addPayment')}</button></div>
  </form>
</Dialog>

<style>
  .doc-header { display: flex; align-items: center; gap: .9rem; flex-wrap: wrap; margin-bottom: 1rem; }
  .doc-title { flex: 1; min-width: 0; }
  h1 { overflow-wrap: anywhere; }
  .locked { display: flex; align-items: center; gap: .5rem; }
  .doc-layout { display: grid; grid-template-columns: minmax(0, 1fr) 340px; gap: 1rem; align-items: start; }
  .doc-main, .doc-side { display: grid; gap: 1rem; min-width: 0; }
  .block { display: grid; gap: .75rem; padding: 1rem 1.1rem; min-width: 0; margin: 0; }
  .block h2 { font-size: 1rem; display: flex; align-items: center; gap: .5rem; }
  .results { list-style: none; margin: 0; padding: 0; max-height: 300px; overflow: auto; border: 1px solid var(--border); border-radius: var(--radius); }
  .results li + li { border-top: 1px solid var(--border); }
  .results button { display: flex; align-items: center; gap: .75rem; width: 100%; border: 0; border-radius: 0; box-shadow: none; text-align: start; padding: .5rem .75rem; }
  .results .empty { padding: .75rem; }
  .result-name { flex: 1; display: grid; min-width: 0; }
  .result-name small, .sku { color: var(--muted); font-weight: 500; }
  .result-price { font-weight: 650; white-space: nowrap; }
  .sku { display: block; font-size: .82rem; }
  .document-lines.editing { min-width: 720px; }
  .document-lines.editing td:nth-child(2) { width: 90px; min-width: 90px; }
  .document-lines.editing td:nth-child(3) { width: 140px; min-width: 130px; }
  .document-lines.editing td:nth-child(4) { width: 90px; min-width: 90px; }
  .customer-chip { display: flex; align-items: center; gap: .5rem; min-height: var(--control-height); padding: 0 .75rem; border-radius: var(--radius); background: var(--surface-alt); }
  .customer-chip strong { flex: 1; min-width: 0; overflow-wrap: anywhere; }
  .facts { display: grid; gap: .45rem; margin: 0; }
  .facts div { display: flex; justify-content: space-between; gap: 1rem; align-items: baseline; }
  .facts dt { color: var(--muted); }
  .facts dd { margin: 0; font-weight: 650; white-space: nowrap; }
  .facts .grand { border-top: 1px solid var(--border); padding-top: .6rem; }
  .facts .grand dt { color: var(--text); font-weight: 700; }
  .facts .grand dd { font-size: 1.5rem; }
  .facts .due dd { color: var(--danger); }
  .facts .due.settled dd { color: var(--success); }
  .actions-stack { display: grid; gap: .5rem; }
  .actions-stack button { justify-content: center; }
  .actions-stack button.secondary:not(:hover) { background: var(--surface); border-color: var(--border); color: var(--text); }
  .actions-stack button.secondary:hover:not(:disabled) { background: var(--surface-alt); border-color: var(--border); color: var(--text); }
  @media (max-width: 1100px) { .doc-layout { grid-template-columns: minmax(0, 1fr); } }
</style>
