<script lang="ts">
  import { Save } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { errorMessage } from '../../lib/errors';
  import { t } from '../../lib/i18n.svelte';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import type { Supplier } from './types';
  let { open = $bindable(false), id = null, onsaved }: { open?: boolean; id?: number | null; onsaved?: (id: number, name: string) => void } = $props();
  type Fields = Pick<Supplier, 'name' | 'phone' | 'address' | 'nif' | 'rc' | 'note' | 'active'>;
  const blank = (): Fields => ({ name: '', phone: '', address: '', nif: '', rc: '', note: '', active: true });
  let supplier = $state<Fields>(blank());
  let loading = $state(false);
  let ready = $state(false);
  let pending = $state(false);
  let error = $state('');
  let generation = 0;
  const uid = $props.id();
  const formId = `${uid}-form`;
  async function load(target: number | null) {
    const request = ++generation;
    loading = true; ready = false; error = ''; supplier = blank();
    try {
      if (target !== null) {
        const found = await execute<Supplier>('get_supplier', { id: target });
        if (request !== generation) return;
        supplier = { name: found.name, phone: found.phone, address: found.address, nif: found.nif, rc: found.rc, note: found.note, active: found.active };
      }
      ready = true;
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  $effect(() => { if (open) void load(id); else generation++; });
  async function save(event: SubmitEvent) {
    event.preventDefault(); if (pending || !ready) return;
    pending = true; error = '';
    try {
      const name = supplier.name.trim();
      const result = await execute<{ id: number }>('save_supplier', { ...supplier, name, id });
      open = false; onsaved?.(result.id, name);
    } catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<Dialog bind:open title={t(id === null ? 'supply.newSupplier' : 'supply.editSupplier')} busy={pending}>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>{:else if !ready}<button type="button" onclick={() => void load(id)}>{t('common.retry')}</button>{:else}
    <form id={formId} onsubmit={save}><fieldset disabled={pending}><div class="form-grid">
      <label class="field full">{t('supply.supplierName')}<input bind:value={supplier.name} required maxlength={300} autocomplete="organization" placeholder={t('supply.supplierNameExample')} /></label>
      <label class="field full">{t('supply.phone')}<input type="tel" bind:value={supplier.phone} maxlength={2000} autocomplete="tel" /></label>
      <details class="full more" open={id !== null && Boolean(supplier.address || supplier.nif || supplier.rc || supplier.note)}>
        <summary>{t('supply.moreDetails')}</summary>
        <div class="form-grid">
          <label class="field full">{t('supply.address')}<textarea bind:value={supplier.address} maxlength={2000} rows="2"></textarea></label>
          <label class="field">{t('supply.nif')}<input bind:value={supplier.nif} maxlength={2000} /></label>
          <label class="field">{t('supply.rc')}<input bind:value={supplier.rc} maxlength={2000} /></label>
          <label class="field full">{t('supply.note')}<textarea bind:value={supplier.note} maxlength={2000} rows="2"></textarea></label>
        </div>
      </details>
      {#if id !== null}<label class="checkbox full"><input type="checkbox" bind:checked={supplier.active} />{t('supply.activeSupplier')}</label>{/if}
    </div></fieldset></form>
  {/if}
  {#snippet footer()}
    <button type="button" disabled={pending} onclick={() => open = false}>{t('common.cancel')}</button>
    <button class="primary" type="submit" form={formId} disabled={pending || !ready}><Save size={18} />{t(pending ? 'common.saving' : 'common.save')}</button>
  {/snippet}
</Dialog>

<style>
  .more summary { cursor: pointer; font-weight: 600; color: var(--primary); padding-block: .35rem; }
  .more[open] summary { margin-bottom: .75rem; }
</style>
