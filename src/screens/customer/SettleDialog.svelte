<script lang="ts">
  import { Check } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { errorMessage } from '../../lib/errors';
  import { t } from '../../lib/i18n.svelte';
  import { setting } from '../../lib/settings.svelte';
  import { money } from '../../lib/format';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import MoneyInput from '../../lib/ui/MoneyInput.svelte';
  let { open = $bindable(false), debtId, remaining, direction, ondone }: { open?: boolean; debtId: number; remaining: number; direction: 'weOwe' | 'theyOwe'; ondone?: () => void } = $props();
  const methods = ['cash', 'card', 'transfer', 'cheque', 'other'];
  let amount = $state(0);
  let method = $state('cash');
  let note = $state('');
  let pending = $state(false);
  let error = $state('');
  const uid = $props.id();
  const formId = `${uid}-settle`;
  const decimals = $derived(Number(setting('currency.decimals', '2')));
  $effect(() => { if (open) { amount = remaining; method = 'cash'; note = ''; error = ''; } });
  async function save(event: SubmitEvent) {
    event.preventDefault(); if (pending) return;
    pending = true; error = '';
    try { await execute('settle_debt', { debtId, amount, method, note: note.trim() }); open = false; ondone?.(); }
    catch (cause) { error = errorMessage(cause); }
    finally { pending = false; }
  }
</script>

<Dialog bind:open title={t(direction === 'weOwe' ? 'customers.settlePay' : 'customers.settleCollect')} busy={pending}>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  <form id={formId} onsubmit={save}><fieldset disabled={pending}><div class="form-grid">
    <p class="field-help full">{t('customers.remaining')}: <strong>{money(remaining)}</strong></p>
    <div class="field"><MoneyInput label={t('common.amount')} bind:value={amount} {decimals} min={1} max={remaining} /></div>
    <label class="field">{t('documents.paymentMethod')}<select bind:value={method}>{#each methods as item}<option value={item}>{t(`print.${item}`)}</option>{/each}</select></label>
    <label class="field full">{t('common.note')}<input bind:value={note} maxlength={500} /></label>
  </div></fieldset></form>
  {#snippet footer()}
    <button type="button" disabled={pending} onclick={() => open = false}>{t('common.cancel')}</button>
    <button type="submit" form={formId} class="primary" disabled={pending}><Check size={16} />{t('customers.settleConfirm')}</button>
  {/snippet}
</Dialog>
