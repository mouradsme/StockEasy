<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus, Pencil, ChevronLeft, ChevronRight, BellRing, ArrowDownLeft, ArrowUpRight, CircleCheck, Users, FolderOpen, Search } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { navigate } from '../lib/router.svelte';
  import { money } from '../lib/format';
  import CustomerEditor, { type Customer } from './CustomerEditor.svelte';
  import type { PriceLevel } from './ProductEditor.svelte';
  interface Balance { customerId: number; theyOwe: number; weOwe: number; overdue: number; oldestDays: number }
  let rows = $state<Customer[]>([]);
  let levels = $state<PriceLevel[]>([]);
  let balances = $state<Map<number, Balance>>(new Map());
  let query = $state('');
  let offset = $state(0);
  let total = $state(0);
  const limit = 25;
  let loading = $state(true);
  let error = $state('');
  let notice = $state(false);
  let editing = $state(false);
  let selected = $state<number | null>(null);
  let generation = 0;
  type Filter = 'all' | 'theyOwe' | 'late';
  let filter = $state<Filter>('all');
  const owedToUs = $derived([...balances.values()].reduce((sum, row) => sum + row.theyOwe, 0));
  const countToUs = $derived([...balances.values()].filter(row => row.theyOwe > 0).length);
  const countLate = $derived([...balances.values()].filter(row => row.theyOwe > 0 && row.overdue > 0).length);
  function matches(id: number, key: Filter) { const balance = balances.get(id); return key === 'late' ? (balance?.theyOwe ?? 0) > 0 && (balance?.overdue ?? 0) > 0 : (balance?.theyOwe ?? 0) > 0; }
  function show(next: Filter) { filter = filter === next ? 'all' : next; void load(true); }
  const detailed = $derived(can('documents.view') || can('customers.debts'));
  async function load(reset = false) {
    if (reset) offset = 0;
    const request = ++generation; loading = true; error = '';
    try {
      const [result, nextLevels, owed] = await Promise.all([
        execute<{ rows: Customer[]; total: number }>('list_customers', filter === 'all' ? { query, offset, limit } : { query, offset: 0, limit: 500 }),
        execute<PriceLevel[]>('list_price_levels'),
        detailed ? execute<{ rows: Balance[] }>('customer_balances') : Promise.resolve({ rows: [] as Balance[] }),
      ]);
      if (request !== generation) return;
      if (offset > 0 && offset >= result.total) { offset = Math.max(0, Math.floor((result.total - 1) / limit) * limit); await load(); return; }
      balances = new Map(owed.rows.map(row => [row.customerId, row])); levels = nextLevels;
      if (filter === 'all') { rows = result.rows; total = result.total; }
      else { const key = filter; rows = result.rows.filter(row => matches(row.id, key)); total = rows.length; }
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });
  function edit(id: number | null) { selected = id; editing = true; notice = false; }
  function open(id: number) { if (detailed) navigate('customer', { id: String(id) }); else if (can('customers.edit')) edit(id); }
</script>

<div class="page">
  <header class="page-header"><h1>{t('customers.title')}</h1>{#if can('customers.edit')}<button class="primary" onclick={() => edit(null)}><Plus size={18} />{t('customers.new')}</button>{/if}</header>
  {#if detailed}<div class="owed-cards">
    <button type="button" class="owed-card to-us" aria-pressed={filter === 'theyOwe'} onclick={() => show('theyOwe')}>
      <span class="owed-icon"><ArrowDownLeft size={24} /></span>
      <span class="owed-text"><span>{t('customers.cardToUs')}</span><strong>{money(owedToUs)}</strong><small>{t('customers.cardSeeList')}</small></span>
    </button>
    <button type="button" class="owed-card debtors" class:has-late={countLate > 0} aria-pressed={filter === 'late'} onclick={() => show('late')}>
      <span class="owed-icon"><Users size={24} /></span>
      <span class="owed-text"><span>{t('customers.cardDebtors')}</span><strong>{t('customers.debtorCount', { count: countToUs })}</strong><small>{countLate ? t('customers.cardLate', { count: countLate }) : t('customers.cardNoLate')}</small></span>
    </button>
  </div>{/if}
  <form class="toolbar" onsubmit={(event) => { event.preventDefault(); void load(true); }}>
    <div class="search-field grow"><Search size={18} /><input aria-label={t('customers.search')} placeholder={t('customers.search')} bind:value={query} oninput={() => void load(true)} /></div>
    {#if filter !== 'all'}<button type="button" onclick={() => show(filter)}>{t('customers.showAll')}</button>{/if}
  </form>
  {#if filter !== 'all'}<p class="filter-note" class:to-us={filter === 'theyOwe'} class:by-us={filter === 'late'}>{t(filter === 'theyOwe' ? 'customers.onlyToUs' : 'customers.onlyLate')}</p>{/if}
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if notice}<p class="alert success" role="status">{t('common.saved')}</p>{/if}
  {#if loading && !rows.length}<p role="status">{t('common.loading')}</p>{:else if !error}<div class="table-wrap"><table class="customers"><thead><tr><th>{t('customers.customer')}</th><th>{t('customers.phone')}</th>{#if detailed}<th>{t('customers.balance')}</th>{/if}<th><span class="sr-only">{t('common.actions')}</span></th></tr></thead><tbody>
    {#each rows as row (row.id)}{@const balance = balances.get(row.id)}<tr class:row-to-us={!!balance?.theyOwe} class:row-by-us={!balance?.theyOwe && !!balance?.weOwe} class:inactive={!row.active}>
      <td><button type="button" class="link-button name" onclick={() => open(row.id)}>{row.name}</button>
        <div class="tags">{#if row.priceLevelId !== null}<span class="badge">{levels.find(level => level.id === row.priceLevelId)?.name}</span>{/if}{#if !row.active}<span class="badge">{t('common.inactive')}</span>{/if}</div></td>
      <td class="phone">{row.phone || '—'}</td>
      {#if detailed}<td><div class="balances">
        {#if balance?.theyOwe}<span class="amount to-us"><ArrowDownLeft size={18} /><span>{t('customers.owesUs')}</span><strong>{money(balance.theyOwe)}</strong></span>{/if}
        {#if balance?.weOwe}<span class="amount by-us"><ArrowUpRight size={18} /><span>{t('customers.weOweAmount')}</span><strong>{money(balance.weOwe)}</strong></span>{/if}
        {#if balance?.overdue}<span class="badge warning"><BellRing size={14} />{t('customers.late', { count: balance.overdue })}</span>{/if}
        {#if !balance?.theyOwe && !balance?.weOwe}<span class="amount settled"><CircleCheck size={18} />{t('customers.nothingDue')}</span>{/if}
      </div></td>{/if}
      <td><div class="actions">{#if detailed}<button class="row-action" aria-label={`${t('common.open')} ${row.name}`} onclick={() => open(row.id)}><FolderOpen size={16} />{t('common.open')}</button>{/if}{#if can('customers.edit')}<button class="row-action" aria-label={`${t('common.edit')} ${row.name}`} onclick={() => edit(row.id)}><Pencil size={16} />{t('common.edit')}</button>{/if}</div></td>
    </tr>{:else}<tr><td colspan={detailed ? 4 : 3} class="empty-state">{t(filter === 'all' ? 'customers.empty' : 'customers.emptyFilter')}</td></tr>{/each}
  </tbody></table></div>
    {#if filter === 'all'}<footer class="pagination"><span>{t('common.results', { count: total })}</span><div class="button-group"><button class="row-action" aria-label={t('common.previous')} disabled={offset === 0} onclick={() => { offset -= limit; void load(); }}><ChevronLeft size={18} />{t('common.previous')}</button><span>{t('common.pageOf', { page: Math.floor(offset / limit) + 1, total: Math.max(1, Math.ceil(total / limit)) })}</span><button class="row-action" aria-label={t('common.next')} disabled={offset + limit >= total} onclick={() => { offset += limit; void load(); }}>{t('common.next')}<ChevronRight size={18} /></button></div></footer>{/if}
  {/if}
</div>
<CustomerEditor bind:open={editing} id={selected} onsaved={() => { notice = true; void load(); }} />

<style>
  /* Green = money coming to us, red = money we must give back. Always paired with an arrow and words, never colour alone. */
  .owed-cards { display: grid; grid-template-columns: repeat(auto-fit, minmax(16rem, 1fr)); gap: 1rem; margin-bottom: 1rem; }
  .owed-card { justify-content: flex-start; gap: 1rem; padding: 1rem 1.25rem; min-height: 5.5rem; text-align: start; border-width: 2px; border-radius: calc(var(--radius) + 4px); }
  .owed-card.to-us { border-color: color-mix(in srgb, var(--success) 35%, var(--border)); background: var(--success-soft); }
  .owed-card.debtors { border-color: color-mix(in srgb, var(--warning) 40%, var(--border)); background: var(--warning-soft); }
  .owed-card[aria-pressed='true'].to-us { border-color: var(--success); box-shadow: 0 0 0 3px color-mix(in srgb, var(--success) 25%, transparent); }
  .owed-card[aria-pressed='true'].debtors { border-color: var(--warning); box-shadow: 0 0 0 3px color-mix(in srgb, var(--warning) 25%, transparent); }
  .debtors .owed-icon { background: var(--warning); }
  .debtors .owed-text strong { color: var(--text); }
  .debtors.has-late small { color: var(--danger); font-weight: 700; }
  .owed-icon { display: grid; place-items: center; width: 3rem; height: 3rem; border-radius: 50%; color: var(--surface); flex-shrink: 0; }
  .to-us .owed-icon { background: var(--success); }
  .owed-text { display: grid; gap: .1rem; color: var(--text); font-weight: 600; }
  .owed-text strong { font-size: 1.6rem; line-height: 1.2; }
  .to-us .owed-text strong { color: var(--success); }
  .owed-text small { color: var(--muted); font-weight: 500; }
  .grow { flex: 1; }
  .filter-note { margin: 0 0 .75rem; font-weight: 650; }
  .filter-note.to-us { color: var(--success); }
  .filter-note.by-us { color: var(--danger); }
  .customers td { vertical-align: middle; }
  .customers tr.row-to-us td:first-child { box-shadow: inset 4px 0 0 var(--success); }
  .customers tr.row-by-us td:first-child { box-shadow: inset 4px 0 0 var(--danger); }
  .customers tr.inactive .name { color: var(--muted); }
  .name { font-size: 1.05rem; font-weight: 700; }
  .tags { display: flex; gap: .35rem; margin-top: .25rem; }
  .tags:empty { display: none; }
  .phone { white-space: nowrap; }
  .balances { display: flex; flex-wrap: wrap; gap: .5rem; align-items: center; }
  .amount { display: inline-flex; align-items: center; gap: .4rem; padding: .3rem .75rem; border-radius: 999px; font-weight: 600; white-space: nowrap; }
  .amount strong { font-size: 1.05rem; }
  .amount.to-us { background: var(--success-soft); color: var(--success); }
  .amount.by-us { background: var(--danger-soft); color: var(--danger); }
  .amount.settled { color: var(--muted); padding-inline: 0; font-weight: 500; }
  .actions { display: flex; gap: .5rem; justify-content: flex-end; }
</style>
