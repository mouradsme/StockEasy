<script lang="ts">
  import { PackageCheck } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { errorMessage } from '../../lib/errors';
  import { t } from '../../lib/i18n.svelte';
  import { can, session } from '../../lib/session.svelte';
  import { register } from '../../lib/register.svelte';
  import { money, quantity } from '../../lib/format';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import PaymentFields from './PaymentFields.svelte';
  import type { PurchaseLine } from './types';
  let { open = $bindable(false), purchaseId, supplierName, total, lines, ondone }: {
    open?: boolean; purchaseId: number; supplierName: string; total: number; lines: PurchaseLine[]; ondone?: (number: string, products: number) => void;
  } = $props();
  let choice = $state<'all' | 'part' | 'later'>('all');
  let amount = $state(0);
  let method = $state('cash');
  let fromDrawer = $state(true);
  let pending = $state(false);
  let error = $state('');
  const drawerSession = $derived(register.current && register.current.userId === session.user?.userId ? register.current.id : null);
  const uid = $props.id();
  const formId = `${uid}-receive`;
  const mayPay = $derived(can('supply.pay'));
  $effect(() => { if (open) { choice = mayPay ? 'all' : 'later'; amount = total; method = 'cash'; fromDrawer = true; error = ''; } });
  async function receive(event: SubmitEvent) {
    event.preventDefault(); if (pending) return;
    pending = true; error = '';
    const paid = choice === 'all' ? total : choice === 'part' ? amount : 0;
    const payment = paid > 0 ? { amount: paid, method, sessionId: method === 'cash' && fromDrawer ? drawerSession : null } : null;
    try {
      const result = await execute<{ number: string; products: number }>('receive_purchase', { id: purchaseId, payment });
      open = false; ondone?.(result.number, result.products);
    } catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<Dialog bind:open title={t('supply.receiveTitle')} busy={pending} wide>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  <form id={formId} onsubmit={receive}><fieldset disabled={pending} class="steps">
    <section>
      <h3><span class="step-number">1</span>{t('supply.receiveCheck')}</h3>
      <p class="field-help">{t('supply.receiveCheckHelp')}</p>
      <ul class="received">
        {#each lines as line}<li><span>{line.name}</span><strong>+ {quantity(line.qty)} {line.unit}</strong></li>{/each}
      </ul>
    </section>
    <section>
      <h3><span class="step-number">2</span>{t('supply.howPaid', { supplier: supplierName })}</h3>
      <p class="total-line">{t('supply.totalToPay')} <strong>{money(total)}</strong></p>
      <div class="choices" role="radiogroup" aria-label={t('supply.howPaid', { supplier: supplierName })}>
        {#each (['all', 'part', 'later'] as const) as item}
          <label class="choice" class:selected={choice === item} class:disabled={item !== 'later' && !mayPay}>
            <input type="radio" name="paid-choice" value={item} bind:group={choice} disabled={item !== 'later' && !mayPay} />
            <strong>{t(`supply.paid_${item}`)}</strong><small>{t(`supply.paid_${item}Help`)}</small>
          </label>
        {/each}
      </div>
      {#if choice !== 'later'}<div class="pay-fields"><PaymentFields bind:amount bind:method bind:fromDrawer max={total} showAmount={choice === 'part'} /></div>{/if}
      {#if choice === 'later'}<p class="alert warning">{t('supply.paidLaterNote', { amount: money(total), supplier: supplierName })}</p>{/if}
    </section>
  </fieldset></form>
  {#snippet footer()}
    <button type="button" disabled={pending} onclick={() => open = false}>{t('common.cancel')}</button>
    <button class="primary big" type="submit" form={formId} disabled={pending}><PackageCheck size={20} />{t(pending ? 'common.saving' : 'supply.addToStock')}</button>
  {/snippet}
</Dialog>

<style>
  .steps { display: grid; gap: 1.25rem; }
  section { display: grid; gap: .6rem; }
  h3 { display: flex; align-items: center; gap: .6rem; font-size: 1.1rem; }
  .step-number { display: grid; place-items: center; width: 1.8rem; height: 1.8rem; border-radius: 50%; background: var(--primary); color: var(--on-primary); font-size: .95rem; flex-shrink: 0; }
  .received { list-style: none; margin: 0; padding: 0; border: 1px solid var(--border); border-radius: var(--radius); max-height: 14rem; overflow-y: auto; }
  .received li { display: flex; justify-content: space-between; gap: 1rem; padding: .55rem .85rem; border-bottom: 1px solid var(--border); }
  .received li:last-child { border-bottom: 0; }
  .received strong { color: var(--success); white-space: nowrap; font-variant-numeric: tabular-nums; }
  .total-line { margin: 0; font-size: 1.05rem; }
  .total-line strong { font-size: 1.3rem; font-family: var(--font-heading); }
  .choices { display: grid; grid-template-columns: repeat(auto-fit, minmax(170px, 1fr)); gap: .6rem; }
  .choice { display: grid; gap: .2rem; padding: .85rem 1rem; border: 2px solid var(--border); border-radius: var(--radius-lg); cursor: pointer; background: var(--surface); }
  .choice input { position: absolute; opacity: 0; pointer-events: none; }
  .choice:has(input:focus-visible) { outline: 2px solid var(--primary); outline-offset: 2px; }
  .choice.selected { border-color: var(--primary); background: var(--primary-soft); }
  .choice.disabled { opacity: .5; cursor: not-allowed; }
  .choice small { color: var(--muted); }
  .pay-fields { display: grid; gap: .75rem; }
</style>
