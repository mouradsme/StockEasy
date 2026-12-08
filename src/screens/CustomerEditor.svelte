<script module lang="ts">
  export interface Customer {
    id: number; name: string; phone: string; email: string; address: string;
    nif: string; nis: string; rc: string; ai: string; priceLevelId: number | null; active: boolean;
  }
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { Save, X } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import type { PriceLevel } from './ProductEditor.svelte';
  let { id = router.params.id ? Number(router.params.id) : null, onsaved = () => navigate('customers'), onclose = () => navigate('customers') }:
    { id?: number | null; onsaved?: () => void; onclose?: () => void } = $props();
  let customer = $state<Omit<Customer, 'id'>>({ name: '', phone: '', email: '', address: '', nif: '', nis: '', rc: '', ai: '', priceLevelId: null, active: true });
  let levels = $state<PriceLevel[]>([]);
  let loading = $state(true);
  let ready = $state(false);
  let pending = $state(false);
  let saved = $state(false);
  let error = $state('');
  let alive = true;
  async function load() {
    loading = true; error = '';
    try {
      const nextLevels = await execute<PriceLevel[]>('list_price_levels');
      if (!alive) return;
      levels = nextLevels;
      if (id !== null) {
        let offset = 0;
        while (alive) {
          const result = await execute<{ rows: Customer[]; total: number }>('list_customers', { offset, limit: 100, query: '' });
          if (!alive) return;
          const found = result.rows.find(row => row.id === id);
          if (found) { customer = found; break; }
          offset += 100;
          if (offset >= result.total || result.rows.length === 0) throw { code: 'not_found', message: 'errors.notFound' };
        }
      }
      ready = true;
    } catch (cause) { if (alive) error = errorMessage(cause); }
    finally { if (alive) loading = false; }
  }
  onMount(() => { void load(); return () => { alive = false; }; });
  async function save(event: SubmitEvent) {
    event.preventDefault(); if (pending || !ready || !can('customers.edit')) return;
    pending = true; error = ''; saved = false;
    try { await execute('save_customer', { ...customer, id }); saved = true; onsaved(); }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<section>
  <header class="page-header"><h2>{t(id === null ? 'customers.new' : 'customers.edit')}</h2><button class="icon-button" title={t('common.close')} aria-label={t('common.close')} disabled={pending} onclick={onclose}><X size={18} /></button></header>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if saved}<p class="alert success" role="status">{t('common.saved')}</p>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>{:else if !ready}<button onclick={() => void load()}>{t('common.retry')}</button>{:else}
    <form onsubmit={save}><fieldset disabled={pending || !can('customers.edit')}><div class="form-grid">
      <label class="field full">{t('customers.name')}<input bind:value={customer.name} required maxlength={300} autocomplete="organization" /></label>
      <label class="field">{t('customers.phone')}<input type="tel" bind:value={customer.phone} maxlength={2000} autocomplete="tel" /></label>
      <label class="field">{t('customers.email')}<input type="email" bind:value={customer.email} maxlength={2000} autocomplete="email" /></label>
      <label class="field full">{t('customers.address')}<textarea bind:value={customer.address} maxlength={2000} autocomplete="street-address"></textarea></label>
      {#each ['nif', 'nis', 'rc', 'ai'] as key}<label class="field">{t(`customers.${key}`)}<input bind:value={customer[key as 'nif' | 'nis' | 'rc' | 'ai']} maxlength={2000} /></label>{/each}
      <label class="field">{t('customers.priceLevel')}<select bind:value={customer.priceLevelId}><option value={null}>{t('products.defaultPrice')}</option>{#each levels as level}<option value={level.id}>{level.name}</option>{/each}</select></label>
      <label class="checkbox"><input type="checkbox" bind:checked={customer.active} />{t('customers.active')}</label>
    </div></fieldset><footer class="dialog-footer"><button type="button" disabled={pending} onclick={onclose}>{t('common.cancel')}</button>{#if can('customers.edit')}<button type="submit" disabled={pending || saved}><Save size={16} />{t(pending ? 'common.saving' : 'common.save')}</button>{/if}</footer></form>
  {/if}
</section>