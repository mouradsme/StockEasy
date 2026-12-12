<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus, Pencil, RefreshCw, ChevronLeft, ChevronRight, BellRing } from 'lucide-svelte';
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
  const detailed = $derived(can('documents.view') || can('customers.debts'));
  async function load(reset = false) {
    if (reset) offset = 0;
    const request = ++generation; loading = true; error = '';
    try {
      const [result, nextLevels, owed] = await Promise.all([
        execute<{ rows: Customer[]; total: number }>('list_customers', { query, offset, limit }),
        execute<PriceLevel[]>('list_price_levels'),
        detailed ? execute<{ rows: Balance[] }>('customer_balances') : Promise.resolve({ rows: [] as Balance[] }),
      ]);
      if (request !== generation) return;
      if (offset > 0 && offset >= result.total) { offset = Math.max(0, Math.floor((result.total - 1) / limit) * limit); await load(); return; }
      rows = result.rows; total = result.total; levels = nextLevels; balances = new Map(owed.rows.map(row => [row.customerId, row]));
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });
  function edit(id: number | null) { selected = id; editing = true; notice = false; }
  function open(id: number) { if (detailed) navigate('customer', { id: String(id) }); else if (can('customers.edit')) edit(id); }
</script>

<div class="page">
  <header class="page-header"><h1>{t('customers.title')}</h1>{#if can('customers.edit')}<button class="primary" onclick={() => edit(null)}><Plus size={18} />{t('customers.new')}</button>{/if}</header>
  <form class="toolbar" onsubmit={(event) => { event.preventDefault(); void load(true); }}><input class="search" aria-label={t('customers.search')} placeholder={t('customers.search')} bind:value={query} oninput={() => void load(true)} /><button type="button" class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading} onclick={() => void load()}><RefreshCw size={18} /></button></form>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if notice}<p class="alert success" role="status">{t('common.saved')}</p>{/if}
  {#if loading && !rows.length}<p role="status">{t('common.loading')}</p>{:else if !error}<div class="table-wrap"><table><thead><tr><th>{t('customers.name')}</th><th>{t('customers.phone')}</th><th>{t('customers.priceLevel')}</th>{#if detailed}<th class="numeric">{t('customers.theyOwe')}</th><th class="numeric">{t('customers.weOwe')}</th>{/if}<th>{t('common.status')}</th><th>{t('common.actions')}</th></tr></thead><tbody>
    {#each rows as row (row.id)}{@const balance = balances.get(row.id)}<tr>
      <td><button type="button" class="link-button" onclick={() => open(row.id)}><strong>{row.name}</strong></button>{#if row.email}<div class="field-help">{row.email}</div>{/if}</td>
      <td>{row.phone}</td>
      <td>{#if row.priceLevelId !== null}<span class="badge">{levels.find(level => level.id === row.priceLevelId)?.name}</span>{:else}<span class="muted">{t('customers.standardPrice')}</span>{/if}</td>
      {#if detailed}<td class="numeric">{#if balance?.theyOwe}<strong>{money(balance.theyOwe)}</strong>{#if balance.overdue}<span class="badge warning" title={t('customers.overdueHint')}><BellRing size={12} />{balance.overdue}</span>{/if}{:else}<span class="muted">—</span>{/if}</td><td class="numeric">{#if balance?.weOwe}<strong class="owed">{money(balance.weOwe)}</strong>{:else}<span class="muted">—</span>{/if}</td>{/if}
      <td><span class="badge" class:success={row.active}>{t(row.active ? 'common.active' : 'common.inactive')}</span></td>
      <td><div class="actions">{#if can('customers.edit')}<button class="row-action" title={t('common.edit')} aria-label={`${t('common.edit')} ${row.name}`} onclick={() => edit(row.id)}><Pencil size={16} />{t('common.edit')}</button>{/if}</div></td>
    </tr>{:else}<tr><td colspan={detailed ? 7 : 5} class="empty-state">{t('customers.empty')}</td></tr>{/each}
  </tbody></table></div>
    <footer class="pagination"><span>{t('common.results', { count: total })}</span><div class="button-group"><button class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={offset === 0} onclick={() => { offset -= limit; void load(); }}><ChevronLeft size={18} />{t('common.previous')}</button><span>{t('common.pageOf', { page: Math.floor(offset / limit) + 1, total: Math.max(1, Math.ceil(total / limit)) })}</span><button class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={offset + limit >= total} onclick={() => { offset += limit; void load(); }}>{t('common.next')}<ChevronRight size={18} /></button></div></footer>
  {/if}
</div>
<CustomerEditor bind:open={editing} id={selected} onsaved={() => { notice = true; void load(); }} />

<style>
  .owed { color: var(--warning); }
  td.numeric .badge { margin-inline-start: .4rem; }
</style>
