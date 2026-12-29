<script lang="ts">
  import { stockIgnored, settingEnabled } from '../lib/settings.svelte';
  import { date as formatDate, group, quantity } from '../lib/format';
  import { onMount, tick, untrack } from 'svelte';
  import { Search, ScanBarcode, Plus, Trash2, ShoppingBasket, CreditCard, Printer, History, RotateCcw, ChevronLeft, ChevronRight, UserRound, UserPlus, Check, X, Minus, Tag, Percent, Tags, ChevronUp, ChevronDown } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { t, locale } from '../lib/i18n.svelte';
  import { can, session } from '../lib/session.svelte';
  import { register, autoRegister } from '../lib/register.svelte';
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
  import FormulaQtyDialog from './parts/FormulaQtyDialog.svelte';
  import { arrowKeys } from '../lib/ui/keyboard';
  import PriceDialog from './parts/PriceDialog.svelte';
  import VariantDialog from './parts/VariantDialog.svelte';
  import { unitSymbol, listAttributes, salePlan, type Attribute, type CategoryInfo } from '../lib/catalog/catalog';
  let { active = true, ondirty }: { active?:boolean; ondirty?:(dirty:boolean)=>void } = $props();
  function intoTopbar(node: HTMLElement) {
    document.getElementById('topbar-extra')?.append(node);
    return { destroy: () => node.remove() };
  }
  interface Level { id:number; name:string; isDefault:boolean }
  interface Customer { id:number; name:string; priceLevelId:number|null; active:boolean }
  interface Ticket { id:number; number:string; date:string; totalTtc:number; status:string }
  let products = $state<Product[]>([]);
  let categories = $state<CategoryInfo[]>([]);
  let attributes = $state<Attribute[]>([]);
  let formulaProduct = $state<Product|null>(null);
  let formulaOpen = $state(false);
  let unpriced = $state<Product|null>(null);
  let priceOpen = $state(false);
  let parent = $state<Product|null>(null);
  let variantsOpen = $state(false);
  /** Products in this sale whose price was typed at the counter. */
  const typed = new Set<number>();
  let levels = $state<Level[]>([]);
  let query = $state('');
  let categoryId = $state<number|null>(null);
  let adjusting = $state<number|null>(null);
  let ticketDiscountOpen = $state(false);
  const useBarcodes = $derived(settingEnabled('products.useBarcodes'));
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
      const result = await execute<{rows:Product[];total:number}>('search_products',{query,categoryId,limit,offset,...(query.trim() ? {sellable:true} : {grouped:true})});
      if (request === generation) { products = result.rows; totalProducts = result.total; }
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  async function initialize() {
    try {
      [levels,categories,attributes] = await Promise.all([execute<Level[]>('list_price_levels'),execute<CategoryInfo[]>('list_categories'),listAttributes()]);
      priceLevelId = levels.find(level => level.isDefault)?.id ?? levels[0]?.id ?? 0;
      await search();
      initialized = true;
    } catch (cause) { error = errorMessage(cause); }
  }
  onMount(() => { void initialize(); return () => { generation++; customerGeneration++; }; });
  // The till stays mounted so the cart survives page changes: reload lists and stock each time it is shown again.
  let initialized = false;
  async function refreshLists() {
    try {
      const [nextLevels, nextCategories, nextAttributes] = await Promise.all([execute<Level[]>('list_price_levels'), execute<CategoryInfo[]>('list_categories'), listAttributes()]);
      levels = nextLevels; categories = nextCategories; attributes = nextAttributes;
      if (!levels.some(level => level.id === priceLevelId)) priceLevelId = levels.find(level => level.isDefault)?.id ?? levels[0]?.id ?? 0;
      if (categoryId !== null && !categories.some(category => category.id === categoryId)) categoryId = null;
      await search();
    } catch (cause) { error = errorMessage(cause); }
  }
  $effect(() => {
    const visible = router.current === 'pos';
    untrack(() => { if (visible && initialized) void refreshLists(); });
  });
  // The screen stays mounted while hidden; refresh the catalogue whenever the cashier comes back to it.
  let wasVisible = true;
  $effect(() => {
    const visible = router.current === 'pos';
    untrack(() => { if (visible && !wasVisible && levels.length) void search(); wasVisible = visible; });
  });
  /** Each tariff keeps its own colour so the cashier always sees which prices are in use. */
  function tariffIndex(id:number) { return Math.max(0, levels.findIndex(level => level.id === id)) % 6; }
  function add(product:Product, computed?:{ qty:number; detail:string; measure?:number }) {
    // An item with variants is only a heading: pick the variant first.
    if (product.variantCount) { parent = product; variantsOpen = true; return; }
    if (!product.prices.some(price => price.priceLevelId === priceLevelId)) {
      // No price at this tariff: use the one already typed in this sale, or ask for it.
      const line = lines.find(line => line.productId === product.id && line.typedPrice);
      if (line) product = withPrice(product, line.unitPrice);
      else if (can('pos.price_override')) { unpriced = product; priceOpen = true; return; }
      else { error = t('errors.priceMissing'); return; }
      typed.add(product.id);
    }
    // Products sold by length, area or volume, or with counter attributes, first ask for the pieces and values.
    if (!computed && salePlan(product, categories, attributes)) {
      formulaProduct = product; formulaOpen = true; return;
    }
    try {
      lines = addProduct(lines,product,priceLevelId,computed).map(line => typed.has(line.productId) ? { ...line, typedPrice:true } : line);
      error = ''; lastSale = null; readyForNext();
    }
    catch (cause) { error = errorMessage(cause); }
  }
  function withPrice(product:Product, price:number):Product {
    return { ...product, prices:[...product.prices.filter(item => item.priceLevelId !== priceLevelId), { priceLevelId, price }] };
  }
  async function priced(price:number, keep:boolean) {
    if (!unpriced) return;
    if (keep) await execute('set_price', { productId:unpriced.id, priceLevelId, price });
    const product = withPrice(unpriced, price);
    products = products.map(item => item.id === product.id && keep ? product : item);
    typed.add(product.id);
    priceOpen = false; // before the quantity dialog of articles sold by length or area opens
    await tick();
    add(product);
  }
  async function pickVariant(variant:Product) {
    variantsOpen = false;
    await tick();
    add(variant);
  }
  // Hidden to leave the room to the articles; the button shows which category filters them.
  let showCategories = $state(false);
  let searchInput = $state<HTMLInputElement>();
  let grid = $state<HTMLDivElement>();
  let payButton = $state<HTMLButtonElement>();
  const autofocus = (node:HTMLInputElement) => { setTimeout(() => node.focus()); };
  const toSearch = () => searchInput?.focus();
  // After the dialogs have closed and given the focus back to where they were opened from.
  const readyForNext = () => setTimeout(() => { if (!document.querySelector('dialog[open]')) toSearch(); }, 30);
  const firstTile = () => grid?.querySelector<HTMLButtonElement>('button:not(:disabled)');
  $effect(() => { if (active) readyForNext(); });
  function searchKeys(event:KeyboardEvent) {
    if (event.key === 'Escape' && query) { event.preventDefault(); query = ''; void search(true); }
    // Enter on an empty box moves on to the payment.
    else if (event.key === 'Enter' && !query.trim() && lines.length) { event.preventDefault(); payButton?.focus(); }
  }
  // The article the arrows were last on, to come back to it.
  let lastTile:HTMLElement|undefined;
  function shortcuts(event:KeyboardEvent) {
    if (!active || document.querySelector('dialog[open]')) return;
    // Arrows go to the articles wherever the focus is; inside the grid it has already moved.
    if (event.key.startsWith('Arrow') && !event.defaultPrevented && !event.ctrlKey && !event.metaKey && !event.altKey) {
      const tile = lastTile?.isConnected && !lastTile.matches(':disabled') ? lastTile : firstTile();
      if (tile && !grid?.contains(document.activeElement)) { event.preventDefault(); tile.focus(); }
      return;
    }
    if (event.key === 'F2') { event.preventDefault(); toSearch(); }
    else if (event.key === 'F9' && payButton && !payButton.disabled) { event.preventDefault(); paymentOpen = true; }
  }
  async function scan(event:SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    try {
      const product = query.trim() ? await execute<Product|null>('lookup_barcode',{code:query.trim()}) : null;
      if (product) { query = ''; add(product); }
      await search(true);
      // A typed name is not a barcode: go on to the first article found.
      if (!product) { busy = false; await tick(); firstTile()?.focus(); }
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
          if (!price && !line.typedPrice) throw new Error('errors.priceMissing');
          return {...line,unitPrice:price?.price ?? line.unitPrice,taxRate:records[index].taxRate};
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
  function completed(result:SaleResult) { lines = []; typed.clear(); discount = 0; ticketDiscountOpen = false; adjusting = null; lastSale = result; error = ''; readyForNext(); void search(); if (setting('pos.autoPrint') === '1') void printTicket(result.id); }
  function clear() { if (window.confirm(t('pos.clearConfirm'))) { lines = []; typed.clear(); discount = 0; ticketDiscountOpen = false; adjusting = null; } }
</script>

<svelte:window onkeydown={shortcuts}/>
<div class="page pos-page tariff-{tariffIndex(priceLevelId)}">
  <h1 class="sr-only">{t('pos.title')}</h1>
  <!-- The price tariffs sit in the top bar, beside the page title; this screen stays mounted while hidden. -->
  {#if active && levels.length > 1}<div class="tariff-host"><div class="tariff-bar" role="group" aria-label={t('pos.priceLevel')} use:intoTopbar>
    <span class="tariff-title"><Tag size={18}/>{t('pos.priceLevel')}</span>
    {#each levels as level (level.id)}<button type="button" class="tariff tariff-{tariffIndex(level.id)}" aria-pressed={priceLevelId === level.id} disabled={busy} onclick={() => reprice(level.id)}>{#if priceLevelId === level.id}<Check size={18}/>{/if}{level.name}{#if customer?.priceLevelId === level.id}<span class="pill-note" title={t('pos.customerPriceHint')}>· {t('pos.customerPrice')}</span>{/if}</button>{/each}
  </div></div>{/if}
  {#if error}<p class="alert error" role="alert">{error}<button class="icon-button ghost" aria-label={t('common.close')} onclick={() => error = ''}><X size={17}/></button></p>{/if}
  {#if !session.noRegisters && !register.current && !register.loading}<div class="alert"><span>{t(autoRegister() ? 'pos.registerAutoFailed' : 'pos.registerRequired')}</span><button onclick={() => navigate('registers')}>{t('pos.openRegister')}</button></div>{/if}
  {#if lastSale}<div class="sale-complete" role="status"><div><strong>{t('pos.saleComplete')} · {lastSale.number}</strong><p>{t('pos.change')}: {group(fixed(lastSale.change,decimals))} {symbol}</p></div><button onclick={() => lastSale && printTicket(lastSale.id)} disabled={busy}><Printer size={18}/>{t('common.print')}</button></div>{/if}
  {#if showCategories}
  <div id="pos-categories" class="pill-row" role="group" aria-label={t('products.category')}>
    <button type="button" class="pill" aria-pressed={categoryId === null} onclick={() => { categoryId = null; void search(true); }}>{t('common.all')}</button>
    {#each categories as category (category.id)}<button type="button" class="pill" aria-pressed={categoryId === category.id} onclick={() => { categoryId = category.id; void search(true); }}>{category.name}</button>{/each}
  </div>
  {/if}
  <div class="pos-layout">
    <section class="pos-catalog" aria-label={t('products.title')}>
      <form class="toolbar" onsubmit={scan}><div class="search search-field">{#if useBarcodes}<ScanBarcode size={20}/>{:else}<Search size={20}/>{/if}<input bind:this={searchInput} onkeydown={searchKeys} aria-label={t(useBarcodes ? 'pos.search' : 'pos.searchName')} placeholder={t(useBarcodes ? 'pos.search' : 'pos.searchName')} bind:value={query} oninput={() => void search(true)} autocomplete="off"/></div>{#if categories.length}<button type="button" class="category-toggle" class:filtering={categoryId !== null} aria-expanded={showCategories} aria-controls="pos-categories" onclick={() => showCategories = !showCategories}><Tags size={18}/>{categories.find(category => category.id === categoryId)?.name ?? t('products.category')}{#if showCategories}<ChevronUp size={16}/>{:else}<ChevronDown size={16}/>{/if}</button>{/if}<button type="button" onclick={recent} disabled={busy}><History size={18}/>{t('pos.recentTickets')}</button></form>
      {#if loading}<p role="status" class="muted">{t('common.loading')}</p>{/if}
      <p class="keys muted">{t('pos.keys')}</p>
      <div class="product-grid" aria-busy={loading} bind:this={grid} data-arrows use:arrowKeys={toSearch} onfocusin={(event) => lastTile = event.target as HTMLElement}>
        {#each products as product}<button class="product-tile" disabled={busy || paymentOpen} onclick={() => add(product)}><span class="product-code">{#if useBarcodes}<ScanBarcode size={20}/>{/if}<span>{product.sku}</span><Plus size={16}/></span><strong>{product.name}</strong>{#if product.variantCount}<span class="product-stock">{t('pos.variantCount',{count:product.variantCount})}</span>{:else}{#if !stockIgnored()}<span class="product-stock">{quantity(product.stockQty)} {product.unit}</span>{/if}<span class="price">{group(fixed(product.prices.find(price => price.priceLevelId === priceLevelId)?.price ?? 0,decimals))} {symbol}</span>{/if}</button>{/each}
      </div>
      {#if !loading && !products.length}<div class="empty-state"><ShoppingBasket size={35}/><p>{t('pos.noResults')}</p></div>{/if}
      <div class="pagination"><span class="muted">{t('common.results',{count:totalProducts})}</span><div class="button-group"><button class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={loading || offset === 0} onclick={() => {offset -= limit; void search();}}><ChevronLeft size={18}/>{t('common.previous')}</button><button class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={loading || offset+limit >= totalProducts} onclick={() => {offset += limit; void search();}}>{t('common.next')}<ChevronRight size={18}/></button></div></div>
    </section>
    <section class="pos-receipt" aria-label={t('pos.cart')}>
      <header class="receipt-header"><h2><ShoppingBasket size={20}/>{t('pos.cart')}{#if levels.length > 1}<span class="tariff-badge">{levels.find(level => level.id === priceLevelId)?.name}</span>{/if}</h2><button class="ghost customer" disabled={busy} onclick={() => { customerOpen = true; creatingCustomer = false; void findCustomers(true); }}><UserRound size={17}/>{customer?.name ?? t('pos.walkIn')}</button></header>
      <div class="receipt-lines">
        {#each lines as line,index (line.key)}<div class="receipt-line" class:open={adjusting === line.key}>
          <div class="line-head"><strong class="line-name">{line.name}{#if line.detail}<small class="line-detail"> {line.detail}</small>{/if}</strong><strong class="line-total">{group(fixed(totals.rows[index]?.ttc ?? 0,decimals))} {symbol}</strong></div>
          <div class="line-controls">
            <div class="stepper"><button type="button" class="step" aria-label={t('pos.less',{name:line.name})} disabled={line.qty <= 1000} onclick={() => line.qty = Math.max(1000, line.qty - 1000)}><Minus size={20}/></button><input class="whole-qty" type="number" inputmode="numeric" min="1" step="1" aria-label={t('pos.quantityOf',{name:line.name})} value={line.qty / 1000} onkeydown={(event) => { if (event.key === 'Enter') { event.preventDefault(); event.currentTarget.blur(); toSearch(); } }} onchange={(event) => { line.qty = Math.max(1, Math.round(event.currentTarget.valueAsNumber) || 1) * 1000; event.currentTarget.value = String(line.qty / 1000); }}/><button type="button" class="step" aria-label={t('pos.more',{name:line.name})} onclick={() => line.qty += 1000}><Plus size={20}/></button></div>
            <span class="each muted">× {group(fixed(line.unitPrice,decimals))}{#if line.measure} / {unitSymbol(line.unit)}{/if}{#if line.discount > 0}<span class="badge success">−{fixed(line.discount,2)} %</span>{/if}</span>
          </div>
          <div class="line-actions">
            {#if can('pos.price_override') || can('pos.discount')}<button type="button" class="ghost small" aria-expanded={adjusting === line.key} onclick={() => adjusting = adjusting === line.key ? null : line.key}><Tag size={16}/>{t('pos.adjust')}</button>{/if}
            <button type="button" class="ghost small danger-text" aria-label={`${t('pos.remove')} ${line.name}`} onclick={() => { lines = lines.filter((_,position) => position !== index); if (adjusting === line.key) adjusting = null; }}><Trash2 size={16}/>{t('pos.removeShort')}</button>
          </div>
          {#if adjusting === line.key}<div class="line-adjust">
            {#if can('pos.price_override')}<MoneyInput label={t('pos.unitPrice')} bind:value={line.unitPrice} {decimals} min={0} required/>{/if}
            {#if can('pos.discount')}<FixedInput label={t('pos.lineDiscount')} bind:value={line.discount} decimals={2} min={0} max={10000}/>{/if}
            <button type="button" class="adjust-done" onclick={() => adjusting = null}><Check size={17}/>{t('pos.adjustDone')}</button>
          </div>{/if}
        </div>{/each}
        {#if !lines.length}<div class="empty-state"><ShoppingBasket size={32}/><p>{t('pos.empty')}</p></div>{/if}
      </div>
      <footer class="receipt-footer">
        {#if can('pos.discount')}{#if ticketDiscountOpen || discount > 0}<div class="ticket-discount"><FixedInput label={t('pos.ticketDiscount')} bind:value={discount} decimals={2} min={0} max={10000}/><button type="button" class="ghost small" onclick={() => { discount = 0; ticketDiscountOpen = false; }}><X size={16}/>{t('pos.noDiscount')}</button></div>{:else}<button type="button" class="ghost small add-discount" disabled={!lines.length} onclick={() => ticketDiscountOpen = true}><Percent size={16}/>{t('pos.addDiscount')}</button>{/if}{/if}
        <div class="receipt-total"><span>{t('pos.total')}</span><span>{group(fixed(totals.ttc,decimals))} {symbol}</span></div>
        {#if totals.tax > 0}<p class="tax-row">{t('pos.taxIncluded',{amount:`${group(fixed(totals.tax,decimals))} ${symbol}`})}</p>{/if}
        {#if totals.error}<p class="alert error" role="alert">{totals.error}</p>{/if}
        <button bind:this={payButton} class="primary pay" disabled={!lines.length || (!session.noRegisters && !register.current) || busy || !!totals.error} onclick={() => paymentOpen = true}><CreditCard size={20}/>{t('pos.pay')}</button>
        <button class="ghost clear" disabled={!lines.length || busy} onclick={clear}><Trash2 size={16}/>{t('pos.clear')}</button>
      </footer>
    </section>
  </div>
</div>

{#if register.current || session.noRegisters}<PaymentDialog bind:open={paymentOpen} sessionId={register.current?.id ?? null} total={totals.ttc} {lines} {discount} {priceLevelId} customerId={customer?.id ?? null} customerName={customer?.name ?? null} onpickcustomer={() => { customerOpen = true; creatingCustomer = false; customerQuery = ''; void findCustomers(true); }} onnewcustomer={() => { customerOpen = true; customerQuery = ''; startCustomer(); }} oncomplete={completed}/>{/if}
<VariantDialog bind:open={variantsOpen} product={parent} {priceLevelId} {decimals} {symbol} onpick={pickVariant}/>
<PriceDialog bind:open={priceOpen} product={unpriced} tariff={levels.find(level => level.id === priceLevelId)?.name ?? ''} {decimals} onconfirm={priced}/>
<FormulaQtyDialog bind:open={formulaOpen} product={formulaProduct} {categories} {attributes} onconfirm={computed => { if (formulaProduct) add(formulaProduct, computed); }}/>
<Dialog bind:open={customerOpen} title={t(creatingCustomer ? 'customers.new' : 'pos.customer')} busy={savingCustomer}>
  {#if creatingCustomer}
    <form class="quick-customer" onsubmit={createCustomer}>
      {#if customerError}<p class="alert error" role="alert">{customerError}</p>{/if}
      <fieldset disabled={savingCustomer}>
        <div class="form-grid">
          <label class="field full">{t('customers.name')}<input use:autofocus bind:value={draft.name} required maxlength={300} autocomplete="off"/></label>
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
    <form class="toolbar customer-search" onsubmit={event => {event.preventDefault(); void findCustomers(true);}}><input class="search" data-search aria-label={t('common.search')} placeholder={t('customers.search')} bind:value={customerQuery} oninput={() => void findCustomers(true)}/><button type="submit" class="icon-button" aria-label={t('common.search')} title={t('common.search')}><Search size={18}/></button>{#if can('customers.edit')}<button type="button" class="primary" onclick={startCustomer}><UserPlus size={17}/>{t('customers.new')}</button>{/if}</form>
    <div class="customer-list" data-arrows use:arrowKeys>
      <button class="ghost" aria-pressed={!customer} onclick={() => reprice(levels.find(level => level.isDefault)?.id ?? priceLevelId,null)}><UserRound size={17}/>{t('pos.walkIn')}</button>
      {#each customers as selected}<button aria-pressed={customer?.id === selected.id} onclick={() => reprice(selected.priceLevelId ?? levels.find(level => level.isDefault)?.id ?? priceLevelId,selected)} disabled={busy}><UserRound size={17}/>{selected.name}{#if selected.priceLevelId !== null}<span class="badge">{levels.find(level => level.id === selected.priceLevelId)?.name}</span>{/if}</button>{/each}
      {#if !customers.length && customerQuery.trim() && can('customers.edit')}<button type="button" class="ghost create-from-search" onclick={startCustomer}><UserPlus size={17}/>{t('pos.createNamed',{name:customerQuery.trim()})}</button>{/if}
    </div>
    <div class="pagination"><button aria-label={t('common.previous')} disabled={customerOffset === 0} onclick={() => {customerOffset -= 20; void findCustomers();}}><ChevronLeft size={18}/></button><span>{t('common.results',{count:customerTotal})}</span><button aria-label={t('common.next')} disabled={customerOffset+20 >= customerTotal} onclick={() => {customerOffset += 20; void findCustomers();}}><ChevronRight size={18}/></button></div>
  {/if}
</Dialog>
<Dialog bind:open={recentOpen} title={t('pos.recentTickets')} wide>
  <div class="table-wrap"><table><thead><tr><th>{t('common.number')}</th><th>{t('common.date')}</th><th>{t('pos.total')}</th><th>{t('common.actions')}</th></tr></thead><tbody>{#each tickets as ticket}<tr><td>{ticket.number}</td><td>{formatDate(ticket.date)}</td><td class="numeric">{group(fixed(ticket.totalTtc,decimals))}</td><td><div class="actions"><button class="row-action" disabled={busy} title={t('pos.reprint')} aria-label={t('pos.reprint')} onclick={() => printTicket(ticket.id)}><Printer size={17}/>{t('pos.reprint')}</button>{#if can('pos.refund')}<button class="row-action" title={t('pos.refund')} aria-label={t('pos.refund')} disabled={(!session.noRegisters && !register.current) || ticket.status !== 'validated'} onclick={() => {refundTicket = ticket.id; recentOpen = false; refundOpen = true;}}><RotateCcw size={17}/>{t('pos.refund')}</button>{/if}</div></td></tr>{/each}</tbody></table></div>
</Dialog>
{#if (register.current || session.noRegisters) && refundTicket}<RefundDialog bind:open={refundOpen} sessionId={register.current?.id ?? null} ticketId={refundTicket} onrefunded={() => void search()}/>{/if}

<style>
  .search-field { display:flex; align-items:center; gap:.6rem; padding-inline-start:.75rem; border:1px solid var(--border); background:var(--surface); border-radius:var(--radius); }
  .search-field input { border:0; background:transparent; }
  .search-field :global(svg) { color:var(--muted); flex-shrink:0; }
  .product-tile { min-height:152px; gap:.45rem; }
  .product-code { width:100%; display:flex; gap:.4rem; align-items:center; color:var(--muted); font-size:.76rem; }
  .product-code span { flex:1; overflow-wrap:anywhere; }
  .product-stock { color:var(--muted); font-size:.8rem; }
  .category-toggle.filtering { border-color:var(--primary); color:var(--primary); }
  .keys { font-size:.8rem; margin:0 0 .5rem; }
  .whole-qty { width:5rem; text-align:center; }
  .line-detail { color:var(--muted); font-weight:500; margin-inline-start:.35em; }
  .product-tile strong { font-weight:600; }
  .receipt-header h2 { display:flex; gap:.5rem; align-items:center; font-size:1rem; }
  .customer { padding-inline:0; font-size:.85rem; }
  .receipt-line { display:flex; flex-direction:column; gap:.55rem; }
  .receipt-line.open { background:var(--surface-alt); }
  .line-head { display:flex; justify-content:space-between; align-items:baseline; gap:.75rem; }
  .line-name { font-size:1.05rem; }
  .line-total { white-space:nowrap; font-size:1.05rem; }
  .line-controls { display:flex; align-items:center; gap:.75rem; flex-wrap:wrap; }
  .stepper { display:flex; align-items:center; gap:.35rem; }
  .stepper :global(.field) { margin:0; }
  .stepper :global(input) { width:4.5rem; text-align:center; font-size:1.1rem; font-weight:700; }
  .step { width:var(--control-height); padding:0; }
  .each { display:inline-flex; gap:.4rem; align-items:center; }
  .line-actions { display:flex; gap:.5rem; justify-content:flex-end; }
  .small { min-height:calc(var(--control-height) - 6px); font-size:.9rem; }
  .danger-text { color:var(--danger); }
  .line-adjust { display:grid; grid-template-columns:repeat(auto-fit,minmax(9rem,1fr)); gap:.6rem; align-items:end; padding-top:.4rem; border-top:1px dashed var(--border); }
  .ticket-discount { display:flex; gap:.5rem; align-items:end; }
  .add-discount { width:100%; justify-content:flex-start; }
  .tax-row { color:var(--muted); font-size:.85rem; margin:.15rem 0 .4rem; text-align:end; }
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