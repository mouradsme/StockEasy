<script lang="ts">
  import { HandCoins } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { errorMessage } from '../../lib/errors';
  import { t } from '../../lib/i18n.svelte';
  import { register } from '../../lib/register.svelte';
  import { session } from '../../lib/session.svelte';
  import { money } from '../../lib/format';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import PaymentFields from './PaymentFields.svelte';
  let { open = $bindable(false), supplierId, supplierName, purchaseId = null, label = '', remaining, ondone }: {
    open?: boolean; supplierId: number; supplierName: string; purchaseId?: number | null; label?: string; remaining: number; ondone?: () => void;
  } = $props();
  let amount = $state(0);
  let method = $state('cash');
  let fromDrawer = $state(true);
  let note = $state('');
  let pending = $state(false);
  let error = $state('');
  const drawerSession = $derived(register.current && register.current.userId === session.user?.userId ? register.current.id : null);
  const uid = $props.id();
  const formId = `${uid}-pay`;
  $effect(() => { if (open) { amount = remaining; method = 'cash'; fromDrawer = true; note = ''; error = ''; } });
  async function pay(event: SubmitEvent) {
    event.preventDefault(); if (pending) return;
    pending = true; error = '';
    try {
      const sessionId = method === 'cash' && fromDrawer ? drawerSession : null;
      await execute('pay_supplier', { supplierId, purchaseId, amount, method, note: note.trim(), sessionId });
      open = false; ondone?.();
    } catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<Dialog bind:open title={t('supply.paySupplierTitle', { supplier: supplierName })} busy={pending}>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  <form id={formId} onsubmit={pay}><fieldset disabled={pending} class="pay">
    <p class="owed">{label || t('supply.stillOwed')} <strong>{money(remaining)}</strong></p>
    <PaymentFields bind:amount bind:method bind:fromDrawer max={remaining} />
    <label class="field">{t('supply.noteOptional')}<input bind:value={note} maxlength={2000} /></label>
    {#if purchaseId === null}<p class="field-help">{t('supply.payOldestFirst')}</p>{/if}
  </fieldset></form>
  {#snippet footer()}
    <button type="button" disabled={pending} onclick={() => open = false}>{t('common.cancel')}</button>
    <button class="primary" type="submit" form={formId} disabled={pending || remaining <= 0}><HandCoins size={18} />{t(pending ? 'common.saving' : 'supply.recordPayment')}</button>
  {/snippet}
</Dialog>

<style>
  .pay { display: grid; gap: .9rem; }
  .owed { margin: 0; font-size: 1.05rem; }
  .owed strong { font-size: 1.35rem; font-family: var(--font-heading); margin-inline-start: .35rem; }
</style>
