<script lang="ts">
  import { date as formatDate, group, quantity } from '../lib/format';
  import { onMount, untrack } from 'svelte';
  import { Search, ScanBarcode, Plus, Trash2, ShoppingBasket, CreditCard, Printer, History, RotateCcw, ChevronLeft, ChevronRight, UserRound, UserPlus, Check, X } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { t, locale } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { register } from '../lib/register.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { setting } from '../lib/settings.svelte';
  import { errorMessage } from '../lib/errors';
  import { fixed } from '../lib/money';
  import { addProduct, cartTotals, type CartLine, type Product } from '../lib/pos/cart';
  import { printDocument } from '../lib/printing';
  import QtyInput from '../lib/ui/QtyInput.svelte';
  import MoneyInput from '../lib/ui/MoneyInput.svelte';
  import FixedInput from '../lib/ui/FixedInput.svelte';
  import Dialog from '../lib/ui/Dialog.svelte';
  import PaymentDialog, { type SaleResult } from './PaymentDialog.svelte';
  import RefundDialog from './RefundDialog.svelte';
  let { ondirty }: { ondirty?:(dirty:boolean)=>void } = $props();
  interface Level { id:number; name:string; isDefault:boolean }
  interface Customer { id:number; name:string; priceLevelId:number|null; active:boolean }
  interface Ticket { id:number; number:string; date:string; totalTtc:number; status:string }
  let products = $state<Product[]>([]);
  let categories = $state<{ id:number; name:string }[]>([]);
  let levels = $state<Level[]>([]);
  let query = $state('');
  let categoryId = $state<number|null>(null);
  let priceLevelId = $state(0);
  let offset = $state(0);
  let totalProducts = $state(0);
  let lines = $state<CartLine[]>([]);
  let discount = $state(0);
  let customer = $state<Customer|null>(null);
  let customerOpen = $state(false);
  let customerQuery = $state('');
  let customers = $state<Customer[]>([]);
  let customerOffset = $state(0);
  let customerTotal = $state(0);
  let creatingCustomer = $state(false);
  let savingCustomer = $state(false);
  let customerError = $state('');
  let draft = $state({ name:'', phone:'', address:'', nif:'', email:'', priceLevelId:null as number|null });
  let loading = $state(false);
  let busy = $state(false);
  let error = $state('');
  let paymentOpen = $state(false);
  let lastSale = $state<SaleResult|null>(null);
  let recentOpen = $state(false);
  let tickets = $state<Ticket[]>([]);
  let refundOpen = $state(false);
  let refundTicket = $state(0);
  let generation = 0;
  let customerGeneration = 0;
  const limit = 24;
  const decimals = $derived(Number(setting('currency.decimals','2')));
  const symbol = $derived(setting('currency.symbol','DA'));
  const totals = $derived.by(() => {
    try { return { ...cartTotals(lines,discount), error:'' }; }
    catch (cause) { return { rows:[],subtotal:0,ttc:0,ht:0,tax:0,error:errorMessage(cause) }; }
  });
  $effect(() => { ondirty?.(lines.length > 0); });
  async function search(reset = false) {
    if (reset) offset = 0;
    const request = ++generation;
    loading = true;
    try {
      const result = await execute<{rows:Product[];total:number}>('search_products',{query,categoryId,limit,offset});
      if (request === generation) { products = result.rows; totalProducts = result.total; }
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  async function initialize() {
    try {
      [levels,categories] = await Promise.all([execute<Level[]>('list_price_levels'),execute<{id:number;name:string}[]>('list_categories')]);
      priceLevelId = levels.find(level => level.isDefault)?.id ?? levels[0]?.id ?? 0;
      await search();
    } catch (cause) { error = errorMessage(cause); }
  }
  onMount(() => { void initialize(); return () => { generation++; customerGeneration++; }; });
  // The screen stays mounted while hidden; refresh the catalogue whenever the cashier comes back to it.
  let wasVisible = true;
  $effect(() => {
    const visible = router.current === 'pos';
    untrack(() => { if (visible && !wasVisible && levels.length) void search(); wasVisible = visible; });
  });
  function add(product:Product) {
    try { lines = addProduct(lines,product,priceLevelId); error = ''; lastSale = null; }
    catch (cause) { error = errorMessage(cause); }
  }
  async function scan(event:SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    try {
      const product = query.trim() ? await execute<Product|null>('lookup_barcode',{code:query.trim()}) : null;
      if (product) { add(product); query = ''; }
      await search(true);
    } catch (cause) { error = errorMessage(cause); }
    finally { busy = false; }
  }
  async function reprice(next:number, nextCustomer:Customer|null = customer) {
    if (busy) return;
    busy = true; error = '';
    try {
      if (next !== priceLevelId) {
        const records = await Promise.all(lines.map(line => execute<Product>('get_product',{id:line.productId})));
        const updated = lines.map((line,index) => {
          const price = records[index].prices.find(price => price.priceLevelId === next);
          if (!price) throw new Error('errors.priceMissing');
          return {...line,unitPrice:price.price,taxRate:records[index].taxRate};
        });
        lines = updated;
        priceLevelId = next;
      }
      customer = nextCustomer; customerOpen = false;
    } catch (cause) { error = errorMessage(cause); }
    finally { busy = false; }
  }
  async function findCustomers(reset = false) {
    if (reset) customerOffset = 0;
    const request = ++customerGeneration;
    try {
      const result = await execute<{rows:Customer[];total:number}>('list_customers',{query:customerQuery,limit:20,offset:customerOffset});
      if (request === customerGeneration) { customers = result.rows.filter(customer => customer.active); customerTotal = result.total; }
    } catch (cause) { error = errorMessage(cause); }
  }
  function startCustomer() {
    draft = { name:customerQuery.trim(), phone:'', address:'', nif:'', email:'', priceLevelId:null };
    customerError = ''; creatingCustomer = true;
  }
  async function createCustomer(event:SubmitEvent) {
    event.preventDefault();
    if (savingCustomer || busy || !can('customers.edit')) return;
    savingCustomer = true; customerError = '';
    try {
      const name = draft.name.trim();
      const { id } = await execute<{id:number}>('save_customer',{ ...draft, name, nis:'', rc:'', ai:'', active:true, id:null });
      const created:Customer = { id, name, priceLevelId:draft.priceLevelId, active:true };
      creatingCustomer = false; customerQuery = '';
      await reprice(created.priceLevelId ?? levels.find(level => level.isDefault)?.id ?? priceLevelId, created);
    } catch (cause) { customerError = errorMessage(cause); }
    finally { savingCustomer = false; }
  }
  async function printTicket(id:number) {
    if (busy) return;
    busy = true; error = '';
    try { await printDocument(id,'ticket',locale.code); }
    catch (cause) { error = errorMessage(cause); }
    finally { busy = false; }
  }
  async function recent() {
    try { tickets = await execute<Ticket[]>('pos_recent_tickets',{limit:30}); recentOpen = true; }
    catch (cause) { error = errorMessage(cause); }
  }
  function completed(result:SaleResult) { lines = []; discount = 0; lastSale = result; error = ''; void search(); if (setting('pos.autoPrint') === '1') void printTicket(result.id); }
  function clear() { if (window.confirm(t('pos.clearConfirm'))) { lines = []; discount = 0; } }
</script>

<div class="page">
  <header class="page-header"><div><h1>{t('pos.title')}</h1><span class="muted">{t('pos.items',{count:lines.length})}</span></div><button onclick={recent} disabled={busy}><History size={18}/>{t('pos.recentTickets')}</button></header>
  {#if error}<p class="alert error" role="alert">{error}<button class="icon-button ghost" aria-label={t('common.close')} onclick={() => error = ''}><X size={17}/></button></p>{/if}
  {#if !register.current}<div class="alert"><span>{t('pos.registerRequired')}</span><button onclick={() => navigate('registers')}>{t('pos.openRegister')}</button></div>{/if}
  {#if lastSale}<div class="sale-complete" role="status"><div><strong>{t('pos.saleComplete')} · {lastSale.number}</strong><p>{t('pos.change')}: {group(fixed(lastSale.change,decimals))} {symbol}</p></div><button onclick={() => lastSale && printTicket(lastSale.id)} disabled={busy}><Printer size={18}/>{t('common.print')}</button></div>{/if}
  <div class="pos-layout">
    <section class="pos-catalog" aria-label={t('products.title')}>
      <form class="toolbar" onsubmit={scan}><div class="search search-field"><ScanBarcode size={20}/><input aria-label={t('pos.search')} placeholder={t('pos.search')} bind:value={query} oninput={() => void search(true)} autocomplete="off"/></div><button type="submit" class="icon-button" aria-label={t('common.search')} title={t('common.search')} disabled={busy}><Search size={19}/></button></form>
      <div class="toolbar"><select aria-label={t('products.category')} bind:value={categoryId} onchange={() => search(true)}><option value={null}>{t('common.all')}</option>{#each categories as category}<option value={category.id}>{category.name}</option>{/each}</select><label class="field tariff">{t('pos.priceLevel')}{#if customer?.priceLevelId != null && customer.priceLevelId === priceLevelId}<span class="badge success" title={t('pos.customerPriceHint')}>{t('pos.customerPrice')}</span>{/if}<select value={priceLevelId} disabled={busy} onchange={event => reprice(Number(event.currentTarget.value))}>{#each levels as level}<option value={level.id}>{level.name}</option>{/each}</select></label></div>
      {#if loading}<p role="status" class="muted">{t('common.loading')}</p>{/if}
      <div class="product-grid" aria-busy={loading}>
        {#each products as product}<button class="product-tile" disabled={busy || paymentOpen} onclick={() => add(product)}><span class="product-code"><ScanBarcode size={22}/><span>{product.sku}</span><Plus size={16}/></span><strong>{product.name}</strong><span class="product-stock">{quantity(product.stockQty)} {product.unit}</span><span class="price">{group(fixed(product.prices.find(price => price.priceLevelId === priceLevelId)?.price ?? 0,decimals))} {symbol}</span></button>{/each}
      </div>
      {#if !loading && !products.length}<div class="empty-state"><ShoppingBasket size={35}/><p>{t('pos.noResults')}</p></div>{/if}
      <div class="pagination"><span class="muted">{t('common.results',{count:totalProducts})}</span><div class="button-group"><button class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={loading || offset === 0} onclick={() => {offset -= limit; void search();}}><ChevronLeft size={18}/>{t('common.previous')}</button><button class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={loading || offset+limit >= totalProducts} onclick={() => {offset += limit; void search();}}>{t('common.next')}<ChevronRight size={18}/></button></div></div>
    </section>
    <section class="pos-receipt" aria-label={t('pos.cart')}>
      <header class="receipt-header"><h2><ShoppingBasket size={20}/>{t('pos.cart')}</h2><button class="ghost customer" disabled={busy} onclick={() => { customerOpen = true; creatingCustomer = false; void findCustomers(true); }}><UserRound size={17}/>{customer?.name ?? t('pos.walkIn')}</button></header>
      <div class="receipt-lines">
        {#each lines as line,index}<div class="receipt-line"><div><strong>{line.name}</strong><small>{line.sku}</small></div><button class="icon-button ghost" title={t('pos.remove')} aria-label={`${t('pos.remove')} ${line.name}`} onclick={() => lines = lines.filter((_,position) => position !== index)}><Trash2 size={16}/></button><QtyInput label={t('pos.quantity')} bind:value={line.qty} min={1} required/><MoneyInput label={t('pos.unitPrice')} bind:value={line.unitPrice} {decimals} min={0} readonly={!can('pos.price_override')} required/>{#if can('pos.discount')}<FixedInput label={t('pos.lineDiscount')} bind:value={line.discount} decimals={2} min={0} max={10000}/>{/if}<strong class="line-total">{group(fixed(totals.rows[index]?.ttc ?? 0,decimals))} {symbol}</strong></div>{/each}
        {#if !lines.length}<div class="empty-state"><ShoppingBasket size={32}/><p>{t('pos.empty')}</p></div>{/if}
      </div>
      <footer class="receipt-footer">
        {#if can('pos.discount')}<FixedInput label={t('pos.ticketDiscount')} bind:value={discount} decimals={2} min={0} max={10000}/>{/if}
        <div class="tax-row"><span>{t('pos.ht')}</span><span>{group(fixed(totals.ht,decimals))}</span></div><div class="tax-row"><span>{t('pos.tax')}</span><span>{group(fixed(totals.tax,decimals))}</span></div>
        <div class="receipt-total"><span>{t('pos.total')}</span><span>{group(fixed(totals.ttc,decimals))} {symbol}</span></div>
        {#if totals.error}<p class="alert error" role="alert">{totals.error}</p>{/if}
        <button class="primary pay" disabled={!lines.length || !register.current || busy || !!totals.error} onclick={() => paymentOpen = true}><CreditCard size={20}/>{t('pos.pay')}</button>
        <button class="ghost clear" disabled={!lines.length || busy} onclick={clear}><Trash2 size={16}/>{t('pos.clear')}</button>
      </footer>
    </section>
  </div>
</div>

{#if register.current}<PaymentDialog bind:open={paymentOpen} sessionId={register.current.id} total={totals.ttc} {lines} {discount} {priceLevelId} customerId={customer?.id ?? null} oncomplete={completed}/>{/if}
<Dialog bind:open={customerOpen} title={t(creatingCustomer ? 'customers.new' : 'pos.customer')} busy={savingCustomer}>
  {#if creatingCustomer}
    <form class="quick-customer" onsubmit={createCustomer}>
      {#if customerError}<p class="alert error" role="alert">{customerError}</p>{/if}
      <fieldset disabled={savingCustomer}>
        <div class="form-grid">
          <label class="field full">{t('customers.name')}<input bind:value={draft.name} required maxlength={300} autocomplete="off"/></label>
          <label class="field">{t('customers.phone')}<input type="tel" bind:value={draft.phone} maxlength={2000} autocomplete="off"/></label>
          <label class="field">{t('customers.nif')}<input bind:value={draft.nif} maxlength={2000} autocomplete="off"/></label>
          <label class="field full">{t('customers.address')}<input bind:value={draft.address} maxlength={2000} autocomplete="off"/></label>
          <label class="field">{t('customers.email')}<input type="email" bind:value={draft.email} maxlength={2000} autocomplete="off"/></label>
          <label class="field">{t('customers.priceLevel')}<select bind:value={draft.priceLevelId}><option value={null}>{t('customers.standardPrice')}</option>{#each levels as level}<option value={level.id}>{level.name}</option>{/each}</select></label>
        </div>
      </fieldset>
      <p class="field-help">{t('pos.quickCustomerHint')}</p>
      <div class="quick-actions"><button type="button" disabled={savingCustomer} onclick={() => creatingCustomer = false}>{t('common.back')}</button><button type="submit" disabled={savingCustomer || !draft.name.trim()}><Check size={17}/>{t(savingCustomer ? 'common.saving' : 'pos.createAndSelect')}</button></div>
    </form>
  {:else}
    <form class="toolbar customer-search" onsubmit={event => {event.preventDefault(); void findCustomers(true);}}><input class="search" aria-label={t('common.search')} placeholder={t('customers.search')} bind:value={customerQuery} oninput={() => void findCustomers(true)}/><button type="submit" class="icon-button" aria-label={t('common.search')} title={t('common.search')}><Search size={18}/></button>{#if can('customers.edit')}<button type="button" class="primary" onclick={startCustomer}><UserPlus size={17}/>{t('customers.new')}</button>{/if}</form>
    <div class="customer-list">
      <button class="ghost" aria-pressed={!customer} onclick={() => reprice(levels.find(level => level.isDefault)?.id ?? priceLevelId,null)}><UserRound size={17}/>{t('pos.walkIn')}</button>
      {#each customers as selected}<button aria-pressed={customer?.id === selected.id} onclick={() => reprice(selected.priceLevelId ?? levels.find(level => level.isDefault)?.id ?? priceLevelId,selected)} disabled={busy}><UserRound size={17}/>{selected.name}{#if selected.priceLevelId !== null}<span class="badge">{levels.find(level => level.id === selected.priceLevelId)?.name}</span>{/if}</button>{/each}
      {#if !customers.length && customerQuery.trim() && can('customers.edit')}<button type="button" class="ghost create-from-search" onclick={startCustomer}><UserPlus size={17}/>{t('pos.createNamed',{name:customerQuery.trim()})}</button>{/if}
    </div>
    <div class="pagination"><button aria-label={t('common.previous')} disabled={customerOffset === 0} onclick={() => {customerOffset -= 20; void findCustomers();}}><ChevronLeft size={18}/></button><span>{t('common.results',{count:customerTotal})}</span><button aria-label={t('common.next')} disabled={customerOffset+20 >= customerTotal} onclick={() => {customerOffset += 20; void findCustomers();}}><ChevronRight size={18}/></button></div>
  {/if}
</Dialog>
<Dialog bind:open={recentOpen} title={t('pos.recentTickets')} wide>
  <div class="table-wrap"><table><thead><tr><th>{t('common.number')}</th><th>{t('common.date')}</th><th>{t('pos.total')}</th><th>{t('common.actions')}</th></tr></thead><tbody>{#each tickets as ticket}<tr><td>{ticket.number}</td><td>{formatDate(ticket.date)}</td><td class="numeric">{group(fixed(ticket.totalTtc,decimals))}</td><td><div class="actions"><button class="row-action" disabled={busy} title={t('pos.reprint')} aria-label={t('pos.reprint')} onclick={() => printTicket(ticket.id)}><Printer size={17}/>{t('pos.reprint')}</button>{#if can('pos.refund')}<button class="row-action" title={t('pos.refund')} aria-label={t('pos.refund')} disabled={!register.current || ticket.status !== 'validated'} onclick={() => {refundTicket = ticket.id; recentOpen = false; refundOpen = true;}}><RotateCcw size={17}/>{t('pos.refund')}</button>{/if}</div></td></tr>{/each}</tbody></table></div>
</Dialog>
{#if register.current && refundTicket}<RefundDialog bind:open={refundOpen} sessionId={register.current.id} ticketId={refundTicket} onrefunded={() => void search()}/>{/if}

<style>
  .search-field { display:flex; align-items:center; gap:.6rem; padding-inline-start:.75rem; border:1px solid var(--border); background:var(--surface); border-radius:var(--radius); }
  .search-field input { border:0; background:transparent; }
  .search-field :global(svg) { color:var(--muted); flex-shrink:0; }
  .tariff { margin-inline-start:auto; }
  .product-tile { min-height:152px; gap:.45rem; }
  .product-code { width:100%; display:flex; gap:.4rem; align-items:center; color:var(--muted); font-size:.76rem; }
  .product-code span { flex:1; overflow-wrap:anywhere; }
  .product-stock { color:var(--muted); font-size:.8rem; }
  .product-tile strong { font-weight:600; }
  .receipt-header h2 { display:flex; gap:.5rem; align-items:center; font-size:1rem; }
  .customer { padding-inline:0; font-size:.85rem; }
  .receipt-line { grid-template-columns:minmax(0,1fr) minmax(0,1fr); }
  .receipt-line > .icon-button { justify-self:end; }
  .receipt-line small { display:block; color:var(--muted); }
  .line-total { align-self:end; justify-self:end; padding-block:.5rem; }
  .tax-row { display:flex; justify-content:space-between; color:var(--muted); font-size:.88rem; margin-top:.6rem; }
  .pay { min-height:48px; }
  .clear { width:100%; margin-top:.5rem; font-size:.85rem; }
  .customer-list { display:grid; gap:.4rem; margin-block:.5rem; }
  .customer-list button { justify-content:flex-start; }
  .customer-list button[aria-pressed='true'] { border-color:var(--primary); background:var(--primary-soft); color:var(--primary); }
  .create-from-search { color:var(--primary); border:1px dashed var(--primary); }
  .customer-search { flex-wrap:nowrap; }
  .quick-customer { display:grid; gap:1rem; }
  .quick-customer fieldset { border:0; padding:0; }
  .quick-customer .field-help { margin:0; }
  .quick-actions { display:flex; justify-content:end; gap:.5rem; }
  .sale-complete { display:flex; justify-content:space-between; gap:1rem; align-items:center; padding:1rem; margin-block:1rem; border-inline-start:3px solid var(--success); background:var(--success-soft); }
  .sale-complete p { margin:.35rem 0 0; }
  .alert { margin-bottom:1rem; align-items:center; }
  .alert span { flex:1; }
</style>