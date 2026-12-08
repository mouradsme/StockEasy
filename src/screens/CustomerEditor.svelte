<script module lang="ts">
  export interface Customer {
    id: number; name: string; phone: string; email: string; address: string;
    nif: string; nis: string; rc: string; ai: string; priceLevelId: number | null; active: boolean;
  }
</script>

<script lang="ts">
  import { Save } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import Dialog from '../lib/ui/Dialog.svelte';
  import type { PriceLevel } from './ProductEditor.svelte';
  let { open = $bindable(false), id = null, onsaved }: { open?: boolean; id?: number | null; onsaved?: (id: number) => void } = $props();
  const blank = (): Omit<Customer, 'id'> => ({ name: '', phone: '', email: '', address: '', nif: '', nis: '', rc: '', ai: '', priceLevelId: null, active: true });
  let customer = $state<Omit<Customer, 'id'>>(blank());
  let levels = $state<PriceLevel[]>([]);
  let loading = $state(false);
  let ready = $state(false);
  let pending = $state(false);
  let error = $state('');
  let generation = 0;
  const uid = $props.id();
  const formId = `${uid}-form`;
  async function load(target: number | null) {
    const request = ++generation;
    loading = true; ready = false; error = ''; customer = blank();
    try {
      const [nextLevels, found] = await Promise.all([execute<PriceLevel[]>('list_price_levels'), target === null ? null : execute<Customer>('get_customer', { id: target })]);
      if (request !== generation) return;
      levels = nextLevels;
      if (found) { const { id: _, ...rest } = found; customer = rest; }
      ready = true;
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  $effect(() => { if (open) void load(id); else generation++; });
  async function save(event: SubmitEvent) {
    event.preventDefault(); if (pending || !ready || !can('customers.edit')) return;
    pending = true; error = '';
    try {
      const result = await execute<{ id: number }>('save_customer', { ...customer, name: customer.name.trim(), id });
      open = false; onsaved?.(result.id ?? id);
    } catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<Dialog bind:open title={t(id === null ? 'customers.new' : 'customers.edit')} busy={pending} wide>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>{:else if !ready}<button type="button" onclick={() => void load(id)}>{t('common.retry')}</button>{:else}
    <form id={formId} onsubmit={save}><fieldset disabled={pending || !can('customers.edit')}><div class="form-grid">
      <label class="field full">{t('customers.name')}<input bind:value={customer.name} required maxlength={300} autocomplete="organization" /></label>
      <label class="field">{t('customers.phone')}<input type="tel" bind:value={customer.phone} maxlength={2000} autocomplete="tel" /></label>
      <label class="field">{t('customers.email')}<input type="email" bind:value={customer.email} maxlength={2000} autocomplete="email" /></label>
      <label class="field full">{t('customers.address')}<textarea bind:value={customer.address} maxlength={2000} autocomplete="street-address"></textarea></label>
      <label class="field full">{t('customers.priceLevel')}<select bind:value={customer.priceLevelId}><option value={null}>{t('customers.standardPrice')}</option>{#each levels as level}<option value={level.id}>{level.name}</option>{/each}</select><small class="field-help">{t('customers.priceLevelHint')}</small></label>
      {#each ['nif', 'nis', 'rc', 'ai'] as key}<label class="field">{t(`customers.${key}`)}<input bind:value={customer[key as 'nif' | 'nis' | 'rc' | 'ai']} maxlength={2000} /></label>{/each}
      <label class="checkbox"><input type="checkbox" bind:checked={customer.active} />{t('customers.active')}</label>
    </div></fieldset></form>
  {/if}
  {#snippet footer()}
    <button type="button" disabled={pending} onclick={() => open = false}>{t('common.cancel')}</button>
    {#if can('customers.edit')}<button type="submit" form={formId} class="primary" disabled={pending || !ready}><Save size={16} />{t(pending ? 'common.saving' : 'common.save')}</button>{/if}
  {/snippet}
</Dialog>
