<script lang="ts">
  import { Plus, Trash2, Check } from 'lucide-svelte';
  import Dialog from '../lib/ui/Dialog.svelte';
  import MoneyInput from '../lib/ui/MoneyInput.svelte';
  import { execute } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import { errorMessage } from '../lib/errors';
  import { fixed, integer } from '../lib/money';
  import { setting } from '../lib/settings.svelte';
  import type { CartLine } from '../lib/pos/cart';
  export interface SaleResult { id:number; number:string; change:number }
  let { open = $bindable(false), total, lines, discount, sessionId, priceLevelId, customerId, oncomplete }: {
    open?:boolean; total:number; lines:CartLine[]; discount:number; sessionId:number; priceLevelId:number; customerId:number|null; oncomplete:(result:SaleResult)=>void;
  } = $props();
  let payments = $state([{ method:'cash', amount:0 }]);
  let busy = $state(false);
  let error = $state('');
  const decimals = $derived(Number(setting('currency.decimals','2')));
  const amounts = $derived.by(() => {
    try {
      const tendered = integer(payments.reduce((sum, payment) => sum + BigInt(payment.amount), 0n));
      const noncash = integer(payments.filter(payment => payment.method !== 'cash').reduce((sum,payment) => sum + BigInt(payment.amount),0n));
      return { tendered, invalid:noncash > total || payments.some(payment => payment.amount < 0) };
    } catch { return { tendered:0, invalid:true }; }
  });
  $effect(() => { if (open) { payments = [{ method:'cash', amount:total }]; error = ''; } });
  async function submit(event:SubmitEvent) {
    event.preventDefault();
    if (busy || amounts.invalid || amounts.tendered < total) return;
    busy = true; error = '';
    try {
      const result = await execute<SaleResult>('pos_checkout', { sessionId, priceLevelId, customerId, discount, lines:lines.map(line => ({ productId:line.productId,qty:line.qty,unitPrice:line.unitPrice,discount:line.discount })), payments:payments.filter(payment => payment.amount > 0) });
      open = false;
      oncomplete(result);
    } catch (cause) { error = errorMessage(cause); }
    finally { busy = false; }
  }
</script>

<Dialog bind:open title={t('pos.payment')} {busy}>
  <form onsubmit={submit}>
    <div class="receipt-total"><span>{t('pos.total')}</span><span>{fixed(total,decimals)} {setting('currency.symbol','DA')}</span></div>
    {#each payments as payment, index}
      <div class="payment-row">
        <label class="field">{t('pos.payment')}<select bind:value={payment.method} disabled={busy}>{#each ['cash','card','transfer','cheque','other'] as method}<option value={method}>{t(`pos.${method}`)}</option>{/each}</select></label>
        <MoneyInput label={t('pos.received')} bind:value={payment.amount} {decimals} min={0} required disabled={busy}/>
        <button type="button" class="icon-button ghost" disabled={busy || payments.length === 1} title={t('common.delete')} aria-label={t('common.delete')} onclick={() => payments = payments.filter((_,position) => position !== index)}><Trash2 size={17}/></button>
      </div>
    {/each}
    <button type="button" class="ghost" disabled={busy || payments.length >= 20} onclick={() => payments = [...payments,{method:'card',amount:Math.max(0,total-amounts.tendered)}]}><Plus size={17}/>{t('pos.addPayment')}</button>
    <dl class="payment-summary"><dt>{t('pos.remaining')}</dt><dd>{fixed(Math.max(0,total-amounts.tendered),decimals)}</dd><dt>{t('pos.change')}</dt><dd>{fixed(Math.max(0,amounts.tendered-total),decimals)}</dd></dl>
    {#if amounts.invalid}<p class="alert error" role="alert">{t('errors.invalidAmount')}</p>{/if}
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}
    <button type="submit" class="primary checkout" disabled={busy || amounts.invalid || amounts.tendered < total}><Check size={18}/>{t(busy ? 'common.saving' : 'pos.complete')}</button>
  </form>
</Dialog>

<style>
  .payment-row { display:grid; grid-template-columns:minmax(0,1fr) minmax(0,1fr) auto; align-items:end; gap:.5rem; margin-block:.75rem; }
  .payment-summary { display:grid; grid-template-columns:1fr auto; gap:.75rem; padding-block:1rem; border-top:1px solid var(--border); }
  dd { margin:0; font-variant-numeric:tabular-nums; font-weight:600; }
  .checkout { width:100%; }
</style>