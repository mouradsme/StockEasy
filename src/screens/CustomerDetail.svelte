<script lang="ts">
  import { ArrowLeft, Pencil, Plus, HandCoins, Trash2, RefreshCw, Phone, Mail, MapPin, Tag, BellRing, ExternalLink } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { compactMoney, date as formatDate, money, moneyUnit as unitOf, quantity } from '../lib/format';
  import BarChart from '../lib/ui/BarChart.svelte';
  import CustomerEditor, { type Customer } from './CustomerEditor.svelte';
  import DebtDialog, { type DebtDraft } from './customer/DebtDialog.svelte';
  import SettleDialog from './customer/SettleDialog.svelte';
  import CollectDialog from './customer/CollectDialog.svelte';
  import type { PriceLevel } from './ProductEditor.svelte';

  interface OpenItem { type: 'document' | 'debt'; id: number; kind: string; number: string | null; date: string; amount: number; balance: number; reason: string; days: number; dueDate: string | null; overdue: boolean }
  interface Debt { id: number; direction: 'weOwe' | 'theyOwe'; amount: number; reason: string; date: string; settled: number; settlements: { id: number; amount: number; method: string; note: string; createdAt: string }[] }
  interface Detail {
    customer: Customer;
    stats: { count: number; total: number; credits: number; net: number; average: number; firstDate: string | null; lastDate: string | null };
    balance: { theyOwe: number; weOwe: number; net: number };
    openItems: OpenItem[];
    topProducts: { productId: number; name: string; unit: string; qty: number; amount: number; times: number; lastDate: string }[];
    monthly: { month: string; total: number; count: number }[];
    documents: { id: number; kind: string; status: string; number: string | null; date: string; totalTtc: number }[];
    debts: Debt[];
    reminderDays: number;
  }

  const id = $derived(Number(router.params.id));
  let detail = $state<Detail | null>(null);
  let levels = $state<PriceLevel[]>([]);
  let loading = $state(true);
  let error = $state('');
  let editing = $state(false);
  let debtOpen = $state(false);
  let debtDraft = $state<DebtDraft | null>(null);
  let settleOpen = $state(false);
  let settling = $state<{ id: number; remaining: number; direction: 'weOwe' | 'theyOwe' }>({ id: 0, remaining: 0, direction: 'weOwe' });
  let collectOpen = $state(false);
  let collecting = $state({ id: 0, label: '', remaining: 0 });
  let generation = 0;
  const moneyUnit = $derived(unitOf());

  async function load() {
    if (!Number.isSafeInteger(id) || id <= 0) { error = t('errors.notFound'); loading = false; return; }
    const request = ++generation; loading = true; error = '';
    try {
      const [next, nextLevels] = await Promise.all([execute<Detail>('customer_detail', { id }), execute<PriceLevel[]>('list_price_levels')]);
      if (request === generation) { detail = next; levels = nextLevels; }
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  $effect(() => { void id; void load(); return () => { generation++; }; });

  const months = $derived.by(() => {
    const now = new Date();
    const map = new Map(detail?.monthly.map(row => [row.month, row.total]) ?? []);
    return Array.from({ length: 12 }, (_, index) => {
      const date = new Date(now.getFullYear(), now.getMonth() - 11 + index, 1);
      const key = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}`;
      return { label: date.toLocaleDateString(undefined, { month: 'short' }), detail: date.toLocaleDateString(undefined, { month: 'long', year: 'numeric' }), value: map.get(key) ?? 0 };
    });
  });
  const topMax = $derived(Math.max(1, ...(detail?.topProducts.map(item => item.amount) ?? [])));
  const level = $derived(levels.find(item => item.id === detail?.customer.priceLevelId));

  function collect(item: OpenItem) { collecting = { id: item.id, label: itemLabel(item), remaining: item.balance }; collectOpen = true; }
  function openDocument(documentId: number, kind: string) { navigate('documents', { id: String(documentId), kind }); }
  function newDebt() { debtDraft = null; debtOpen = true; }
  function editDebt(debt: Debt) { debtDraft = { id: debt.id, direction: debt.direction, amount: debt.amount, reason: debt.reason, date: debt.date, settled: debt.settled }; debtOpen = true; }
  function settle(debt: Debt) { settling = { id: debt.id, remaining: debt.amount - debt.settled, direction: debt.direction }; settleOpen = true; }
  async function removeDebt(debt: Debt) {
    if (!window.confirm(t('customers.debtDeleteConfirm'))) return;
    try { await execute('delete_debt', { id: debt.id }); await load(); } catch (cause) { error = errorMessage(cause); }
  }
  function itemLabel(item: OpenItem) {
    return item.type === 'debt' ? (item.reason || t(item.kind === 'weOwe' ? 'customers.weOweThem' : 'customers.theyOweUs')) : `${t(`documents.${item.kind}`)} ${item.number ?? ''}`;
  }
</script>

<div class="page">
  <header class="page-header">
    <div class="row">
      <button type="button" class="icon-button" title={t('common.back')} aria-label={t('common.back')} onclick={() => navigate('customers')}><ArrowLeft size={18} /></button>
      <h1>{detail?.customer.name ?? t('customers.title')}</h1>
      {#if detail && !detail.customer.active}<span class="badge">{t('common.inactive')}</span>{/if}
    </div>
    <div class="button-group">
      <button type="button" class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading} onclick={() => void load()}><RefreshCw size={18} /></button>
      {#if detail && can('customers.edit')}<button type="button" onclick={() => editing = true}><Pencil size={17} />{t('common.edit')}</button>{/if}
      {#if detail && can('customers.debts')}<button type="button" class="primary" onclick={newDebt}><Plus size={17} />{t('customers.debtNew')}</button>{/if}
    </div>
  </header>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if loading && !detail}<p role="status">{t('common.loading')}</p>{:else if detail}
    {@const customer = detail.customer}
    <div class="contact row">
      {#if customer.phone}<span><Phone size={15} />{customer.phone}</span>{/if}
      {#if customer.email}<span><Mail size={15} />{customer.email}</span>{/if}
      {#if customer.address}<span><MapPin size={15} />{customer.address}</span>{/if}
      <span><Tag size={15} />{t('customers.priceLevel')}: <strong>{level?.name ?? t('customers.standardPrice')}</strong></span>
    </div>

    <div class="stats">
      <div class="card stat"><span class="stat-label">{t('customers.netSales')}</span><span class="stat-value">{money(detail.stats.net)}</span><span class="stat-note">{t('customers.salesCount', { count: detail.stats.count })}</span></div>
      <div class="card stat"><span class="stat-label">{t('customers.averageBasket')}</span><span class="stat-value">{money(detail.stats.average)}</span><span class="stat-note">{detail.stats.lastDate ? t('customers.lastPurchase', { date: detail.stats.lastDate }) : t('customers.noPurchase')}</span></div>
      <div class="card stat" class:attention={detail.balance.theyOwe > 0}><span class="stat-label">{t('customers.theyOwe')}</span><span class="stat-value">{money(detail.balance.theyOwe)}</span><span class="stat-note">{t('customers.theyOweHint')}</span></div>
      <div class="card stat" class:attention={detail.balance.weOwe > 0}><span class="stat-label">{t('customers.weOwe')}</span><span class="stat-value">{money(detail.balance.weOwe)}</span><span class="stat-note">{t('customers.weOweHint')}</span></div>
    </div>

    <div class="panels">
      <section class="card panel"><div class="panel-head"><h2>{t('customers.monthlySales')}</h2></div><BarChart data={months} format={compactMoney} unit={moneyUnit} tooltip={(value) => money(value)} label={t('customers.monthlySales')} height={200} tickEvery={1} /></section>
      <section class="card panel"><div class="panel-head"><h2>{t('customers.preferredItems')}</h2></div>
        {#if detail.topProducts.length}<ol class="rank">{#each detail.topProducts as item (item.productId)}<li><span class="rank-name">{item.name} <span class="muted">· {quantity(item.qty)} {item.unit} · {t('customers.timesBought', { count: item.times })}</span></span><span class="rank-value">{money(item.amount)}</span><span class="rank-bar"><span style:width="{(item.amount / topMax) * 100}%"></span></span></li>{/each}</ol>
        {:else}<p class="empty-state">{t('customers.noPurchase')}</p>{/if}
      </section>
    </div>

    <section class="card panel span">
      <div class="panel-head"><h2><BellRing size={17} />{t('customers.openBalances')}</h2><span class="field-help">{t('customers.reminderRule', { days: detail.reminderDays })}</span></div>
      <div class="table-wrap"><table><thead><tr><th>{t('common.description')}</th><th>{t('common.date')}</th><th>{t('customers.age')}</th><th class="numeric">{t('customers.theyOwe')}</th><th class="numeric">{t('customers.weOwe')}</th><th>{t('common.actions')}</th></tr></thead><tbody>
        {#each detail.openItems as item (`${item.type}-${item.id}`)}{@const debt = item.type === 'debt' ? detail.debts.find(entry => entry.id === item.id) : undefined}<tr>
          <td>{itemLabel(item)}</td><td>{formatDate(item.date)}</td>
          <td><span class="age" class:overdue={item.overdue}>{#if item.dueDate}{t('customers.dueOn', { date: formatDate(item.dueDate) })}{:else}{t('customers.days', { count: item.days })}{/if}</span></td>
          <td class="numeric">{item.balance > 0 ? money(item.balance) : ''}</td><td class="numeric">{item.balance < 0 ? money(-item.balance) : ''}</td>
          <td><div class="actions">
            {#if item.type === 'document' && item.balance > 0 && (can('documents.create') || can('customers.debts') || can('pos.on_account'))}<button type="button" onclick={() => collect(item)}><HandCoins size={16} />{t('customers.collect')}</button>{/if}
            {#if item.type === 'document'}<button type="button" class="row-action" title={t('common.open')} aria-label={`${t('common.open')} ${itemLabel(item)}`} onclick={() => openDocument(item.id, item.kind)}><ExternalLink size={16} />{t('common.open')}</button>
            {:else if debt && can('customers.debts')}<button type="button" onclick={() => settle(debt)}><HandCoins size={16} />{t(debt.direction === 'weOwe' ? 'customers.settlePay' : 'customers.settleCollect')}</button>{/if}
          </div></td>
        </tr>{:else}<tr><td colspan="6" class="empty-state">{t('customers.allSettled')}</td></tr>{/each}
      </tbody></table></div>
    </section>

    <div class="panels">
      <section class="card panel"><div class="panel-head"><h2>{t('customers.debts')}</h2></div>
        <div class="table-wrap"><table><thead><tr><th>{t('common.date')}</th><th>{t('common.description')}</th><th class="numeric">{t('common.amount')}</th><th class="numeric">{t('customers.settled')}</th><th>{t('common.actions')}</th></tr></thead><tbody>
          {#each detail.debts as debt (debt.id)}<tr>
            <td class="nowrap">{formatDate(debt.date)}</td><td><span class="badge" class:warning={debt.direction === 'weOwe'}>{t(debt.direction === 'weOwe' ? 'customers.weOweThem' : 'customers.theyOweUs')}</span> {debt.reason}</td>
            <td class="numeric">{money(debt.amount)}</td><td class="numeric">{money(debt.settled)}</td>
            <td><div class="actions">{#if can('customers.debts')}<button type="button" class="row-action" title={t('common.edit')} aria-label={t('common.edit')} onclick={() => editDebt(debt)}><Pencil size={16} />{t('common.edit')}</button>{#if debt.settled === 0}<button type="button" class="row-action danger-action danger" title={t('common.delete')} aria-label={t('common.delete')} onclick={() => void removeDebt(debt)}><Trash2 size={16} />{t('common.delete')}</button>{/if}{/if}</div></td>
          </tr>{:else}<tr><td colspan="5" class="empty-state">{t('customers.noDebts')}</td></tr>{/each}
        </tbody></table></div>
      </section>
      <section class="card panel"><div class="panel-head"><h2>{t('customers.recentDocuments')}</h2></div>
        <div class="table-wrap"><table><thead><tr><th>{t('common.number')}</th><th>{t('common.date')}</th><th>{t('common.status')}</th><th class="numeric">{t('print.totalTtc')}</th></tr></thead><tbody>
          {#each detail.documents as document (document.id)}<tr><td>{#if can('documents.view')}<button type="button" class="link-button" onclick={() => openDocument(document.id, document.kind)}>{t(`documents.${document.kind}`)} {document.number ?? ''}</button>{:else}{t(`documents.${document.kind}`)} {document.number ?? ''}{/if}</td><td>{formatDate(document.date)}</td><td><span class="status {document.status}">{t(`documents.${document.status}`)}</span></td><td class="numeric">{money(document.totalTtc)}</td></tr>{:else}<tr><td colspan="4" class="empty-state">{t('common.empty')}</td></tr>{/each}
        </tbody></table></div>
      </section>
    </div>

    <CustomerEditor bind:open={editing} id={customer.id} onsaved={() => void load()} />
    <DebtDialog bind:open={debtOpen} customerId={customer.id} customerName={customer.name} initial={debtDraft} ondone={() => void load()} />
    <CollectDialog bind:open={collectOpen} documentId={collecting.id} label={collecting.label} remaining={collecting.remaining} ondone={() => void load()} />
    <SettleDialog bind:open={settleOpen} debtId={settling.id} remaining={settling.remaining} direction={settling.direction} ondone={() => void load()} />
  {/if}
</div>

<style>
  .contact { color: var(--muted); margin: -.5rem 0 1rem; gap: 1.1rem; font-size: .9rem; }
  .contact span { display: inline-flex; align-items: center; gap: .35rem; }
  .contact strong { color: var(--text); }
</style>
