<script lang="ts">
  import DateInput from '../lib/ui/DateInput.svelte';
  import { group } from '../lib/format';
  import { untrack } from 'svelte';
  import { Plus, Trash2, Check, CalendarClock, UserRound, UserPlus, Users } from 'lucide-svelte';
  import { can } from '../lib/session.svelte';
  import Dialog from '../lib/ui/Dialog.svelte';
  import MoneyInput from '../lib/ui/MoneyInput.svelte';
  import { execute } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import { errorMessage } from '../lib/errors';
  import { fixed, integer } from '../lib/money';
  import { setting } from '../lib/settings.svelte';
  import type { CartLine } from '../lib/pos/cart';
  export interface SaleResult { id:number; number:string; change:number }
  let { open = $bindable(false), total, lines, discount, sessionId, priceLevelId, customerId, customerName = null, onpickcustomer, onnewcustomer, oncomplete }: {
    open?:boolean; total:number; lines:CartLine[]; discount:number; sessionId:number|null; priceLevelId:number; customerId:number|null; customerName?:string|null;
    onpickcustomer?:()=>void; onnewcustomer?:()=>void; oncomplete:(result:SaleResult)=>void;
  } = $props();
  let payments = $state([{ method:'cash', amount:0 }]);
  let busy = $state(false);
  let onAccount = $state(false);
  let dueDate = $state('');
  const today = () => new Date(Date.now() - new Date().getTimezoneOffset() * 60000).toISOString().slice(0, 10);
  function inDays(days:number) { const date = new Date(); date.setDate(date.getDate() + days); return new Date(date.getTime() - date.getTimezoneOffset() * 60000).toISOString().slice(0, 10); }
  let error = $state('');
  const decimals = $derived(Number(setting('currency.decimals','2')));
  const amounts = $derived.by(() => {
    try {
      const tendered = integer(payments.reduce((sum, payment) => sum + BigInt(payment.amount), 0n));
      const noncash = integer(payments.filter(payment => payment.method !== 'cash').reduce((sum,payment) => sum + BigInt(payment.amount),0n));
      return { tendered, invalid:noncash > total || payments.some(payment => payment.amount < 0) };
    } catch { return { tendered:0, invalid:true }; }
  });
  let shownTotal = 0;
  $effect(() => { if (open) { payments = [{ method:'cash', amount:untrack(() => total) }]; shownTotal = untrack(() => total); onAccount = false; dueDate = inDays(30); error = ''; } });
  // Choosing a customer can change the price level, hence the total: follow it if the amount was not typed by hand.
  $effect(() => {
    const next = total;
    untrack(() => {
      if (open && payments.length === 1 && payments[0].amount === (onAccount ? 0 : shownTotal) && !onAccount) payments[0].amount = next;
      shownTotal = next;
    });
  });
  const canTerm = $derived(can('pos.on_account'));
  const owed = $derived(Math.max(0, total - amounts.tendered));
  const ready = $derived(!amounts.invalid && (onAccount ? customerId !== null && (!dueDate || dueDate >= today()) : amounts.tendered >= total));
  function toggleTerm(next:boolean) { onAccount = next; payments = [{ method:'cash', amount:next ? 0 : total }]; }
  async function submit(event:SubmitEvent) {
    event.preventDefault();
    if (busy || !ready) return;
    busy = true; error = '';
    try {
      const result = await execute<SaleResult>('pos_checkout', { sessionId, priceLevelId, customerId, discount, lines:lines.map(line => ({ productId:line.productId,qty:line.qty,unitPrice:line.unitPrice,discount:line.discount,detail:line.detail ?? null,measure:line.measure ?? 0 })), payments:payments.filter(payment => payment.amount > 0), onAccount, dueDate:onAccount && dueDate ? dueDate : null });
      open = false;
      oncomplete(result);
    } catch (cause) { error = errorMessage(cause); }
    finally { busy = false; }
  }
</script>

<Dialog bind:open title={t('pos.payment')} {busy}>
  <form onsubmit={submit}>
    <div class="receipt-total"><span>{t('pos.total')}</span><span>{group(fixed(total,decimals))} {setting('currency.symbol','DA')}</span></div>
    {#if onpickcustomer}<div class="customer-box" class:needed={onAccount && customerId === null}>
      <span class="who"><UserRound size={20}/><span><small>{t('pos.customer')}</small><strong>{customerName ?? t('pos.walkIn')}</strong></span></span>
      <div class="who-actions">
        <button type="button" disabled={busy} onclick={onpickcustomer}><Users size={18}/>{t(customerId === null ? 'pos.chooseCustomer' : 'pos.changeCustomer')}</button>
        {#if onnewcustomer && can('customers.edit')}<button type="button" disabled={busy} onclick={onnewcustomer}><UserPlus size={18}/>{t('customers.new')}</button>{/if}
      </div>
    </div>{/if}
    {#if canTerm}
      <div class="segmented term" role="radiogroup" aria-label={t('pos.paymentMode')}>
        <button type="button" role="radio" aria-checked={!onAccount} disabled={busy} onclick={() => toggleTerm(false)}>{t('pos.payNow')}</button>
        <button type="button" role="radio" aria-checked={onAccount} disabled={busy} onclick={() => toggleTerm(true)}><CalendarClock size={16}/>{t('pos.onAccount')}</button>
      </div>
      {#if onAccount}
        {#if customerId === null}<p class="alert warning" role="alert">{t(onpickcustomer ? 'pos.onAccountPickCustomer' : 'pos.onAccountNeedsCustomer')}</p>{/if}
        <p class="field-help">{t('pos.onAccountHint')}</p>
        <label class="field">{t('pos.dueDate')}<DateInput bind:value={dueDate} min={today()} disabled={busy}/></label>
      {/if}
    {/if}
    {#each payments as payment, index}
      <div class="payment-row">
        <label class="field">{t('pos.payment')}<select bind:value={payment.method} disabled={busy}>{#each ['cash','card','transfer','cheque','other'] as method}<option value={method}>{t(`pos.${method}`)}</option>{/each}</select></label>
        <MoneyInput label={t(onAccount ? 'pos.downPayment' : 'pos.received')} bind:value={payment.amount} {decimals} min={0} required disabled={busy}/>
        <button type="button" class="row-action danger-action ghost" disabled={busy || (payments.length === 1 && !onAccount)} title={t('common.delete')} aria-label={t('common.delete')} onclick={() => payments = payments.filter((_,position) => position !== index)}><Trash2 size={17}/>{t('common.delete')}</button>
      </div>
    {/each}
    <button type="button" class="ghost" disabled={busy || payments.length >= 20} onclick={() => payments = [...payments,{method:'card',amount:Math.max(0,total-amounts.tendered)}]}><Plus size={17}/>{t('pos.addPayment')}</button>
    <dl class="payment-summary"><dt>{t(onAccount ? 'pos.leftOnAccount' : 'pos.remaining')}</dt><dd class:owed={onAccount && owed > 0}>{group(fixed(owed,decimals))}</dd><dt>{t('pos.change')}</dt><dd>{group(fixed(Math.max(0,amounts.tendered-total),decimals))}</dd></dl>
    {#if amounts.invalid}<p class="alert error" role="alert">{t('errors.invalidAmount')}</p>{/if}
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}
    <button type="submit" class="primary checkout" disabled={busy || !ready}><Check size={18}/>{t(busy ? 'common.saving' : onAccount ? 'pos.completeOnAccount' : 'pos.complete')}</button>
  </form>
</Dialog>

<style>
  .payment-row { display:grid; grid-template-columns:minmax(0,1fr) minmax(0,1fr) auto; align-items:end; gap:.5rem; margin-block:.75rem; }
  .payment-summary { display:grid; grid-template-columns:1fr auto; gap:.75rem; padding-block:1rem; border-top:1px solid var(--border); }
  dd { margin:0; font-variant-numeric:tabular-nums; font-weight:600; }
  .checkout { width:100%; }
  .term { display:flex; width:100%; margin-block:.75rem; }
  .term button { flex:1; }
  .owed { color:var(--warning); }
  .customer-box { display:flex; flex-wrap:wrap; gap:.75rem; align-items:center; justify-content:space-between; padding:.75rem; margin-block:.5rem; border:1px solid var(--border); border-radius:var(--radius); background:var(--surface-alt); }
  .customer-box.needed { border:2px solid var(--warning); background:var(--warning-soft); }
  .who { display:flex; gap:.6rem; align-items:center; }
  .who small { display:block; color:var(--muted); }
  .who strong { font-size:1.05rem; }
  .who-actions { display:flex; gap:.5rem; flex-wrap:wrap; }
</style>