<script lang="ts">
  import DateInput from '../../lib/ui/DateInput.svelte';
  import { Save } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { errorMessage } from '../../lib/errors';
  import { t } from '../../lib/i18n.svelte';
  import { setting } from '../../lib/settings.svelte';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import MoneyInput from '../../lib/ui/MoneyInput.svelte';
  export interface DebtDraft { id: number | null; direction: 'weOwe' | 'theyOwe'; amount: number; reason: string; date: string; settled?: number }
  let { open = $bindable(false), customerId, customerName, initial = null, ondone }: { open?: boolean; customerId: number; customerName: string; initial?: DebtDraft | null; ondone?: () => void } = $props();
  const today = () => new Date(Date.now() - new Date().getTimezoneOffset() * 60000).toISOString().slice(0, 10);
  let draft = $state<DebtDraft>({ id: null, direction: 'weOwe', amount: 0, reason: '', date: today() });
  let pending = $state(false);
  let error = $state('');
  const uid = $props.id();
  const formId = `${uid}-debt`;
  const decimals = $derived(Number(setting('currency.decimals', '2')));
  $effect(() => { if (open) { draft = initial ? { ...initial } : { id: null, direction: 'weOwe', amount: 0, reason: '', date: today() }; error = ''; } });
  async function save(event: SubmitEvent) {
    event.preventDefault(); if (pending) return;
    if (draft.amount <= 0) { error = t('errors.invalidAmount'); return; }
    pending = true; error = '';
    try {
      await execute('save_debt', { id: draft.id, customerId, direction: draft.direction, amount: draft.amount, reason: draft.reason.trim(), date: draft.date });
      open = false; ondone?.();
    } catch (cause) { error = errorMessage(cause); }
    finally { pending = false; }
  }
</script>

<Dialog bind:open title={t(draft.id === null ? 'customers.debtNew' : 'customers.debtEdit')} busy={pending}>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  <form id={formId} onsubmit={save}><fieldset disabled={pending}><div class="form-grid">
    <p class="field-help full">{customerName}</p>
    <div class="segmented full" role="radiogroup" aria-label={t('customers.debtDirection')}>
      <button type="button" role="radio" aria-checked={draft.direction === 'weOwe'} class:active={draft.direction === 'weOwe'} onclick={() => draft.direction = 'weOwe'}>{t('customers.weOweThem')}</button>
      <button type="button" role="radio" aria-checked={draft.direction === 'theyOwe'} class:active={draft.direction === 'theyOwe'} onclick={() => draft.direction = 'theyOwe'}>{t('customers.theyOweUs')}</button>
    </div>
    <div class="field"><MoneyInput label={t('common.amount')} bind:value={draft.amount} {decimals} min={draft.settled ?? 1} /></div>
    <label class="field">{t('common.date')}<DateInput bind:value={draft.date} required max={today()} /></label>
    <label class="field full">{t('customers.debtReason')}<input bind:value={draft.reason} maxlength={500} placeholder={t('customers.debtReasonHint')} /></label>
  </div></fieldset></form>
  {#snippet footer()}
    <button type="button" disabled={pending} onclick={() => open = false}>{t('common.cancel')}</button>
    <button type="submit" form={formId} class="primary" disabled={pending}><Save size={16} />{t(pending ? 'common.saving' : 'common.save')}</button>
  {/snippet}
</Dialog>
