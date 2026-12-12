<script lang="ts">
  import { onMount } from 'svelte';
  import { Pencil, ClipboardPlus, Search, Phone } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { errorMessage } from '../../lib/errors';
  import { t } from '../../lib/i18n.svelte';
  import { can } from '../../lib/session.svelte';
  import { navigate } from '../../lib/router.svelte';
  import { date, money } from '../../lib/format';
  import type { Supplier } from './types';
  let { onedit, onorder, revision = 0 }: { onedit: (id: number) => void; onorder: (supplierId: number) => void; revision?: number } = $props();
  let rows = $state<Supplier[]>([]);
  let query = $state('');
  let inactive = $state(false);
  let loading = $state(true);
  let error = $state('');
  let generation = 0;
  async function load() {
    const request = ++generation; loading = true; error = '';
    try {
      const result = await execute<{ rows: Supplier[] }>('list_suppliers', { query, limit: 500, offset: 0, includeInactive: inactive });
      if (request === generation) rows = result.rows;
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => () => { generation++; });
  $effect(() => { void revision; void load(); });
</script>

<div class="toolbar">
  <label class="search-field search"><Search size={18} /><input aria-label={t('supply.searchSuppliers')} placeholder={t('supply.searchSuppliers')} bind:value={query} oninput={() => void load()} /></label>
  <label class="checkbox"><input type="checkbox" bind:checked={inactive} onchange={() => void load()} />{t('supply.showInactive')}</label>
</div>
{#if error}<p class="alert error" role="alert">{error}</p>{/if}
{#if loading && !rows.length}<p role="status">{t('common.loading')}</p>{:else if !error}
  <div class="table-wrap"><table>
    <thead><tr><th>{t('supply.supplierName')}</th><th>{t('supply.phone')}</th><th class="numeric">{t('supply.products')}</th><th>{t('supply.lastPurchase')}</th><th class="numeric">{t('supply.weOwe')}</th><th><span class="sr-only">{t('common.actions')}</span></th></tr></thead>
    <tbody>
      {#each rows as row (row.id)}
        <tr class:inactive={!row.active}>
          <td><button class="link-button" onclick={() => navigate('supplier', { id: String(row.id) })}>{row.name}</button>{#if !row.active}<span class="badge">{t('common.inactive')}</span>{/if}</td>
          <td>{#if row.phone}<span class="phone"><Phone size={15} />{row.phone}</span>{:else}<span class="muted">—</span>{/if}</td>
          <td class="numeric">{row.products ?? 0}</td>
          <td>{row.lastPurchase ? date(row.lastPurchase) : '—'}</td>
          <td class="numeric">{#if row.owed > 0}<strong class="owing">{money(row.owed)}</strong>{:else}<span class="muted">—</span>{/if}</td>
          <td><div class="actions">
            {#if can('supply.edit') && row.active}<button onclick={() => onorder(row.id)}><ClipboardPlus size={17} />{t('supply.newPurchaseShort')}</button>{/if}
            {#if can('supply.edit')}<button onclick={() => onedit(row.id)}><Pencil size={16} />{t('common.edit')}</button>{/if}
          </div></td>
        </tr>
      {:else}<tr><td colspan="6" class="empty-state">{t('supply.noSuppliers')}</td></tr>{/each}
    </tbody>
  </table></div>
{/if}

<style>
  .owing { color: var(--warning); }
  .phone { display: inline-flex; align-items: center; gap: .35rem; }
  tr.inactive td { opacity: .6; }
  .link-button { font-size: 1rem; }
  td .badge { margin-inline-start: .5rem; }
</style>
