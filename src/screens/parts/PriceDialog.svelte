<script lang="ts">
  import { Check } from 'lucide-svelte';
  import { t } from '../../lib/i18n.svelte';
  import { can } from '../../lib/session.svelte';
  import { errorMessage } from '../../lib/errors';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import MoneyInput from '../../lib/ui/MoneyInput.svelte';

  /** Asks the price of an article that has none at the current tariff, and whether to keep it on the article. */
  let { open = $bindable(false), product, tariff, decimals, onconfirm }: {
    open?: boolean;
    product: { name: string } | null;
    tariff: string;
    decimals: number;
    onconfirm: (price: number, keep: boolean) => Promise<void>;
  } = $props();
  let price = $state(0);
  let keep = $state(true);
  let pending = $state(false);
  let error = $state('');
  $effect(() => { if (open && product) { price = 0; keep = true; error = ''; } });
  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (pending) return;
    if (price <= 0) { error = t('errors.invalidAmount'); return; }
    pending = true; error = '';
    try { await onconfirm(price, keep && can('prices.edit')); open = false; }
    catch (cause) { error = errorMessage(cause); }
    finally { pending = false; }
  }
</script>

<Dialog bind:open title={product?.name ?? ''} busy={pending}>
  <form onsubmit={submit} class="price-form">
    <p class="field-help">{t('pos.noPriceHint', { tariff })}</p>
    <MoneyInput label={t('pos.unitPrice')} bind:value={price} {decimals} min={1} required />
    {#if can('prices.edit')}<label class="checkbox"><input type="checkbox" bind:checked={keep} />{t('pos.keepPrice')}</label>{/if}
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}
    <footer class="dialog-footer">
      <button type="button" disabled={pending} onclick={() => open = false}>{t('common.cancel')}</button>
      <button type="submit" class="primary" disabled={pending || price <= 0}><Check size={18} />{t('common.add')}</button>
    </footer>
  </form>
</Dialog>

<style>
  .price-form { display: flex; flex-direction: column; gap: .75rem; min-width: min(340px, 80vw); }
</style>
