<script lang="ts">
  import { stockIgnored } from '../lib/settings.svelte';
  import { onMount } from 'svelte';
  import { RefreshCw, TrendingUp, TrendingDown, PackageX, BellRing, Trophy, Clock, Wallet, Layers } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { navigate } from '../lib/router.svelte';
  import { money, quantity, compactMoney, moneyUnit as unitOf } from '../lib/format';
  import BarChart from '../lib/ui/BarChart.svelte';
  import { dayMonth, displayDate } from '../lib/dates';

  interface Data {
    sales: { count: number; total: number; credits: number; net: number; average: number; margin: number; previousCount: number; previousNet: number };
    daily: { date: string; total: number; count: number }[];
    topProducts: { productId: number; name: string; unit: string; qty: number; amount: number }[];
    categories: { id: number | null; name: string | null; amount: number }[];
    payments: { method: string; amount: number }[];
    hours: { hour: number; count: number; total: number }[];
    lowStock: { id: number; name: string; unit: string; stockQty: number; threshold: number }[];
    lowStockCount: number; stockValue: number; products: number;
    receivables: { theyOwe: number; weOwe: number; overdue: number; customers: { customerId: number; customerName: string; theyOwe: number; weOwe: number; oldestDays: number; overdue: number }[] };
    reminderDays: number;
  }
  const ranges = [7, 30, 90, 365] as const;
  let range = $state<number>(30);
  let data = $state<Data | null>(null);
  let loading = $state(true);
  let error = $state('');
  let generation = 0;
  const moneyUnit = $derived(unitOf());

  function iso(date: Date) { return new Date(date.getTime() - date.getTimezoneOffset() * 60000).toISOString().slice(0, 10); }
  const period = $derived.by(() => { const to = new Date(); const from = new Date(); from.setDate(to.getDate() - (range - 1)); return { from: iso(from), to: iso(to) }; });

  async function load() {
    const request = ++generation; loading = true; error = '';
    try { const next = await execute<Data>('dashboard', period); if (request === generation) data = next; }
    catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });

  const series = $derived.by(() => {
    if (!data) return [];
    const totals = new Map(data.daily.map(row => [row.date, row]));
    const start = new Date(`${period.from}T00:00:00`);
    if (range > 90) {
      const months = new Map<string, number>();
      for (const row of data.daily) months.set(row.date.slice(0, 7), (months.get(row.date.slice(0, 7)) ?? 0) + row.total);
      return Array.from({ length: 12 }, (_, index) => {
        const date = new Date(start.getFullYear(), start.getMonth() + 1 + index, 1);
        const key = `${date.getFullYear()}-${String(date.getMonth() + 1).padStart(2, '0')}`;
        return { label: date.toLocaleDateString(undefined, { month: 'short' }), detail: date.toLocaleDateString(undefined, { month: 'long', year: 'numeric' }), value: months.get(key) ?? 0 };
      });
    }
    return Array.from({ length: range }, (_, index) => {
      const date = new Date(start); date.setDate(start.getDate() + index);
      const row = totals.get(iso(date));
      return { label: range > 7 ? dayMonth(date) : date.toLocaleDateString(undefined, { weekday: 'short' }), detail: `${date.toLocaleDateString(undefined, { weekday: 'long' })} ${displayDate(date)}${row ? ` · ${t('dashboard.salesCount', { count: row.count })}` : ''}`, value: row?.total ?? 0 };
    });
  });
  const hours = $derived(data ? Array.from({ length: 24 }, (_, hour) => ({ label: String(hour), detail: `${hour}:00 – ${hour}:59 · ${t('dashboard.salesCount', { count: data!.hours.find(row => row.hour === hour)?.count ?? 0 })}`, value: data!.hours.find(row => row.hour === hour)?.total ?? 0 })).filter((_, hour, all) => hour >= 6 || all[hour].value > 0) : []);
  const change = $derived(data && data.sales.previousNet > 0 ? Math.round(((data.sales.net - data.sales.previousNet) / data.sales.previousNet) * 1000) / 10 : null);
  const topMax = $derived(Math.max(1, ...(data?.topProducts.map(item => item.amount) ?? [])));
  const categoryMax = $derived(Math.max(1, ...(data?.categories.map(item => item.amount) ?? [])));
  const paymentTotal = $derived(Math.max(1, (data?.payments ?? []).filter(item => item.amount > 0).reduce((sum, item) => sum + item.amount, 0)));
  const marginRate = $derived(data && data.sales.net > 0 ? Math.round((data.sales.margin / data.sales.net) * 1000) / 10 : null);
</script>

<div class="page">
  <header class="page-header">
    <h1>{t('dashboard.title')}</h1>
    <div class="row">
      <div class="segmented" role="radiogroup" aria-label={t('dashboard.period')}>
        {#each ranges as item}<button type="button" role="radio" aria-checked={range === item} class:active={range === item} disabled={loading} onclick={() => { range = item; void load(); }}>{t(`dashboard.range${item}`)}</button>{/each}
      </div>
      <button type="button" class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading} onclick={() => void load()}><RefreshCw size={18} /></button>
    </div>
  </header>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if loading && !data}<p role="status">{t('common.loading')}</p>{:else if data}
    <div class="stats" aria-busy={loading}>
      <div class="card stat"><span class="stat-label">{t('dashboard.netSales')}</span><span class="stat-value">{money(data.sales.net)}</span>
        {#if change !== null}<span class="stat-note" class:up={change >= 0} class:down={change < 0}>{#if change >= 0}<TrendingUp size={13} />{:else}<TrendingDown size={13} />{/if} {change >= 0 ? '+' : ''}{change}% {t('dashboard.vsPrevious')}</span>{:else}<span class="stat-note">{t('dashboard.noComparison')}</span>{/if}</div>
      <div class="card stat"><span class="stat-label">{t('dashboard.sales')}</span><span class="stat-value">{data.sales.count}</span><span class="stat-note">{t('dashboard.average')}: {money(data.sales.average)}</span></div>
      <div class="card stat"><span class="stat-label">{t('dashboard.margin')}</span><span class="stat-value">{money(data.sales.margin)}</span><span class="stat-note">{marginRate !== null ? `${marginRate}% · ` : ''}{t('dashboard.marginHint')}</span></div>
      <button type="button" class="card stat clickable" class:attention={data.receivables.overdue > 0} onclick={() => navigate('customers')} disabled={!can('customers.edit') && !can('documents.view') && !can('customers.debts')}><span class="stat-label"><Wallet size={14} />{t('dashboard.receivables')}</span><span class="stat-value">{money(data.receivables.theyOwe)}</span><span class="stat-note">{t('dashboard.weOwe')}: {money(data.receivables.weOwe)}{#if data.receivables.overdue} · <BellRing size={12} /> {t('dashboard.overdue', { count: data.receivables.overdue })}{/if}</span></button>
      {#if !stockIgnored()}
      <button type="button" class="card stat clickable" class:attention={data.lowStockCount > 0} onclick={() => navigate('stock', { low: '1' })} disabled={!can('stock.view')}><span class="stat-label"><PackageX size={14} />{t('dashboard.lowStock')}</span><span class="stat-value">{data.lowStockCount}</span><span class="stat-note">{t('dashboard.stockValue')}: {money(data.stockValue)}</span></button>
      {/if}
    </div>

    <section class="card panel span chart-panel"><div class="panel-head"><h2>{t(range > 90 ? 'dashboard.monthlyRevenue' : 'dashboard.dailyRevenue')}</h2><span class="field-help">{period.from} → {period.to}</span></div>
      <BarChart data={series} format={compactMoney} unit={moneyUnit} tooltip={(value) => money(value)} label={t('dashboard.dailyRevenue')} height={240} />
    </section>

    <div class="panels">
      <section class="card panel"><div class="panel-head"><h2><Trophy size={17} />{t('dashboard.bestSellers')}</h2></div>
        {#if data.topProducts.length}<ol class="rank">{#each data.topProducts as item (item.productId)}<li><span class="rank-name">{item.name} <span class="muted">· {quantity(item.qty)} {item.unit}</span></span><span class="rank-value">{money(item.amount)}</span><span class="rank-bar"><span style:width="{(item.amount / topMax) * 100}%"></span></span></li>{/each}</ol>{:else}<p class="empty-state">{t('dashboard.noSales')}</p>{/if}
      </section>
      {#if !stockIgnored()}
      <section class="card panel"><div class="panel-head"><h2><PackageX size={17} />{t('dashboard.belowThreshold')}</h2>{#if can('stock.view') && data.lowStockCount}<button type="button" class="link-button" onclick={() => navigate('stock', { low: '1' })}>{t('dashboard.seeAll', { count: data.lowStockCount })}</button>{/if}</div>
        {#if data.lowStock.length}<div class="table-wrap"><table><thead><tr><th>{t('products.name')}</th><th class="numeric">{t('stock.quantity')}</th><th class="numeric">{t('dashboard.threshold')}</th></tr></thead><tbody>{#each data.lowStock as item (item.id)}<tr><td>{item.name}</td><td class="numeric"><span class="badge" class:danger={item.stockQty <= 0} class:warning={item.stockQty > 0}>{quantity(item.stockQty)} {item.unit}</span></td><td class="numeric muted">{quantity(item.threshold)}</td></tr>{/each}</tbody></table></div>{:else}<p class="empty-state">{t('dashboard.stockHealthy')}</p>{/if}
      </section>
      {/if}
      <section class="card panel"><div class="panel-head"><h2><Wallet size={17} />{t('dashboard.owedCustomers')}</h2><span class="field-help">{t('dashboard.reminderAfter', { days: data.reminderDays })}</span></div>
        {#if data.receivables.customers.length}<div class="table-wrap"><table><thead><tr><th>{t('customers.name')}</th><th class="numeric">{t('customers.theyOwe')}</th><th class="numeric">{t('customers.weOwe')}</th><th>{t('customers.age')}</th></tr></thead><tbody>{#each data.receivables.customers as item (item.customerId)}<tr><td>{#if can('documents.view') || can('customers.debts')}<button type="button" class="link-button" onclick={() => navigate('customer', { id: String(item.customerId) })}>{item.customerName}</button>{:else}{item.customerName}{/if}</td><td class="numeric">{item.theyOwe ? money(item.theyOwe) : ''}</td><td class="numeric">{item.weOwe ? money(item.weOwe) : ''}</td><td><span class="age" class:overdue={item.overdue > 0}>{t('customers.days', { count: item.oldestDays })}</span></td></tr>{/each}</tbody></table></div>{:else}<p class="empty-state">{t('customers.allSettled')}</p>{/if}
      </section>
      <section class="card panel"><div class="panel-head"><h2><Layers size={17} />{t('dashboard.byCategory')}</h2></div>
        {#if data.categories.length}<ol class="rank">{#each data.categories as item (item.id ?? 0)}<li><span class="rank-name">{item.name ?? t('dashboard.uncategorized')}</span><span class="rank-value">{money(item.amount)}</span><span class="rank-bar"><span style:width="{(item.amount / categoryMax) * 100}%"></span></span></li>{/each}</ol>{:else}<p class="empty-state">{t('dashboard.noSales')}</p>{/if}
      </section>
      <section class="card panel"><div class="panel-head"><h2><Clock size={17} />{t('dashboard.byHour')}</h2></div>
        {#if data.hours.length}<BarChart data={hours} format={compactMoney} unit={moneyUnit} tooltip={(value) => money(value)} label={t('dashboard.byHour')} height={190} />{:else}<p class="empty-state">{t('dashboard.noSales')}</p>{/if}
      </section>
      <section class="card panel"><div class="panel-head"><h2>{t('dashboard.paymentMethods')}</h2></div>
        {#if data.payments.length}<ol class="rank">{#each data.payments as item (item.method)}<li><span class="rank-name">{t(`print.${item.method}`)}</span><span class="rank-value">{money(item.amount)} <span class="muted">· {Math.round((Math.max(0, item.amount) / paymentTotal) * 100)}%</span></span><span class="rank-bar"><span style:width="{(Math.max(0, item.amount) / paymentTotal) * 100}%"></span></span></li>{/each}</ol>{:else}<p class="empty-state">{t('dashboard.noSales')}</p>{/if}
      </section>
    </div>
  {/if}
</div>

<style>
  .clickable { text-align: start; font: inherit; color: inherit; cursor: pointer; min-height: 0; justify-items: start; }
  .clickable:hover:not(:disabled) { border-color: var(--primary); background: var(--surface); }
  .clickable:disabled { cursor: default; opacity: 1; }
  .chart-panel { margin-bottom: 1rem; }
  .stat-note { display: inline-flex; align-items: center; gap: .25rem; flex-wrap: wrap; }
</style>
