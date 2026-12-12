<script lang="ts">
  import { t } from '../../lib/i18n.svelte';
  import { setting } from '../../lib/settings.svelte';
  import { register } from '../../lib/register.svelte';
  import { session } from '../../lib/session.svelte';
  import MoneyInput from '../../lib/ui/MoneyInput.svelte';
  let { amount = $bindable(0), method = $bindable('cash'), fromDrawer = $bindable(true), max, showAmount = true }: {
    amount?: number; method?: string; fromDrawer?: boolean; max: number; showAmount?: boolean;
  } = $props();
  const methods = ['cash', 'transfer', 'cheque', 'card', 'other'];
  const decimals = $derived(Number(setting('currency.decimals', '2')));
  const drawerOpen = $derived(Boolean(register.current && register.current.userId === session.user?.userId));
</script>

{#if showAmount}<MoneyInput label={t('supply.amountPaid')} bind:value={amount} {decimals} min={1} {max} />{/if}
<fieldset class="methods">
  <legend>{t('supply.paidWith')}</legend>
  <div class="method-grid" role="radiogroup">
    {#each methods as item}
      <label class="method" class:selected={method === item}><input type="radio" name="supplier-method" value={item} bind:group={method} />{t(`print.${item}`)}</label>
    {/each}
  </div>
</fieldset>
{#if method === 'cash' && drawerOpen}
  <label class="checkbox"><input type="checkbox" bind:checked={fromDrawer} />{t('supply.takeFromDrawer')}</label>
{/if}

<style>
  .methods { border: 0; padding: 0; margin: 0; min-width: 0; }
  .methods legend { font-weight: 600; margin-bottom: .4rem; padding: 0; }
  .method-grid { display: flex; flex-wrap: wrap; gap: .5rem; }
  .method { display: inline-flex; align-items: center; gap: .5rem; min-height: var(--control-height); padding: .4rem .9rem; border: 1px solid var(--border); border-radius: var(--radius); background: var(--surface); cursor: pointer; font-weight: 550; }
  .method.selected { border-color: var(--primary); background: var(--primary-soft); color: var(--primary); }
  .method input { accent-color: var(--primary); }
</style>
