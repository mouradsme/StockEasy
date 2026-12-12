<script lang="ts">
  import { date as formatDate, group } from '../lib/format';
  import { Filter, RefreshCw } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t, hasTranslation } from '../lib/i18n.svelte';
  import { fixed as formatFixed } from '../lib/money';
  import { setting } from '../lib/settings.svelte';
  import { can } from '../lib/session.svelte';

  function fixed(value: number) { return group(formatFixed(value, Number(setting('currency.decimals', '2')))); }

  interface Summary { count: number; totalHt: number; totalTax: number; totalTtc: number; sales: number; refunds: number; byKind: Record<string, number> }
  interface Row { id: number; kind: string; number: string; date: string; customerName: string | null; userId: number; totalHt: number; totalTax: number; totalTtc: number; paid: number }
  interface Daily extends Summary { date: string; payments: { method: string; amount: number }[] }
  const now = new Date();
  const today = `${now.getFullYear()}-${String(now.getMonth() + 1).padStart(2, '0')}-${String(now.getDate()).padStart(2, '0')}`;
  const kinds = ['ticket', 'delivery', 'invoice', 'credit'];
  let view = $state<'period' | 'daily'>('period');
  let from = $state(today);
  let to = $state(today);
  let date = $state(today);
  let kind = $state('');
  let userId = $state<number | undefined>();
  let rows = $state<Row[]>([]);
  let summary = $state<Summary | null>(null);
  let daily = $state<Daily | null>(null);
  let pending = $state(false);
  let error = $state('');
  let revision = 0;
  let filters: Record<string, unknown> = { from: today, to: today, kinds: null, userId: null };
  let appliedDate = today;
  const totals = $derived(view === 'daily' ? daily : summary);

  async function load(mode: 'period' | 'daily', apply = false) {
    if (!can('journal.view')) return;
    if (apply) {
      if (mode === 'daily') appliedDate = date;
      else filters = { from, to, kinds: kind ? [kind] : null, userId: userId ?? null };
    }
    const request = ++revision;
    pending = true;
    error = '';
    try {
      if (mode === 'daily') {
        const result = await execute<Daily>('daily_summary', { date: appliedDate });
        if (request === revision) daily = result;
      } else {
        const result = await execute<{ rows: Row[]; summary: Summary }>('sales_journal', filters);
        if (request === revision) { rows = result.rows; summary = result.summary; }
      }
    } catch (cause) { if (request === revision) error = formatError(cause); }
    finally { if (request === revision) pending = false; }
  }

  $effect(() => {
    const mode = view;
    if (can('journal.view')) void load(mode);
    return () => { revision++; };
  });
</script>

<section class="page" aria-busy={pending}>
  <header class="page-header"><h1>{t('journal.title')}</h1><button class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={pending || !can('journal.view')} onclick={() => load(view)}><RefreshCw size={18} /></button></header>
  {#if !can('journal.view')}<p class="alert error" role="alert">{t('errors.denied')}</p>
  {:else}
    <div class="tabs" role="tablist" aria-label={t('journal.title')}>
      <button role="tab" aria-selected={view === 'period'} disabled={pending} onclick={() => view = 'period'}>{t('journal.period')}</button>
      <button role="tab" aria-selected={view === 'daily'} disabled={pending} onclick={() => view = 'daily'}>{t('journal.daily')}</button>
    </div>
    <form class="toolbar section" onsubmit={(event) => { event.preventDefault(); void load(view, true); }}>
      {#if view === 'period'}
        <label class="field">{t('common.from')}<input type="date" bind:value={from} max={to} required disabled={pending} onchange={() => void load(view, true)} /></label>
        <label class="field">{t('common.to')}<input type="date" bind:value={to} min={from} required disabled={pending} onchange={() => void load(view, true)} /></label>
        <label class="field">{t('journal.kind')}<select bind:value={kind} disabled={pending} onchange={() => void load(view, true)}><option value="">{t('common.all')}</option>{#each kinds as item}<option value={item}>{t(`documents.${item}`)}</option>{/each}</select></label>
        <label class="field">{t('journal.user')} ({t('common.reference')})<input type="number" min="1" step="1" bind:value={userId} disabled={pending} onchange={() => void load(view, true)} /></label>
      {:else}
        <label class="field">{t('journal.date')}<input type="date" bind:value={date} required disabled={pending} onchange={() => void load(view, true)} /></label>
      {/if}
    </form>
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}
    {#if pending}<p role="status">{t('common.loading')}</p>{/if}
    {#if totals}
      <div class="summary-strip" aria-label={t('journal.summary')}>
        <div class="summary-item">{t('common.count')}<strong>{totals.count}</strong></div>
        <div class="summary-item">{t('journal.sales')}<strong>{group(fixed(totals.sales))}</strong></div>
        <div class="summary-item">{t('journal.refunds')}<strong>{group(fixed(totals.refunds))}</strong></div>
        <div class="summary-item">{t('journal.netSales')}<strong>{group(fixed(totals.totalTtc))}</strong></div>
        <div class="summary-item">{t('journal.totalHt')}<strong>{group(fixed(totals.totalHt))}</strong></div>
        <div class="summary-item">{t('journal.totalTax')}<strong>{group(fixed(totals.totalTax))}</strong></div>
      </div>
    {/if}
    {#if view === 'period'}
      <div class="table-wrap"><table>
        <thead><tr><th>{t('journal.date')}</th><th>{t('journal.kind')}</th><th>{t('journal.number')}</th><th>{t('journal.customer')}</th><th>{t('journal.user')}</th><th class="numeric">{t('journal.totalHt')}</th><th class="numeric">{t('journal.totalTax')}</th><th class="numeric">{t('journal.totalTtc')}</th><th class="numeric">{t('documents.paid')}</th></tr></thead>
        <tbody>{#each rows as row (row.id)}
          {@const sign = row.kind === 'credit' ? -1 : 1}
          <tr><td>{formatDate(row.date)}</td><td>{t(`documents.${row.kind}`)}</td><td>{row.number}</td><td>{row.customerName ?? t('pos.walkIn')}</td><td>{row.userId}</td><td class="numeric">{group(fixed(sign * row.totalHt))}</td><td class="numeric">{group(fixed(sign * row.totalTax))}</td><td class="numeric">{group(fixed(sign * row.totalTtc))}</td><td class="numeric">{group(fixed(sign * row.paid))}</td></tr>
        {:else}<tr><td colspan="9" class="empty-state">{t(pending ? 'common.loading' : 'journal.empty')}</td></tr>{/each}</tbody>
      </table></div>
    {:else if daily}
      <h2>{t('journal.daily')} · {formatDate(daily.date)}</h2>
      <div class="table-wrap"><table><thead><tr><th>{t('journal.kind')}</th><th class="numeric">{t('journal.totalTtc')}</th></tr></thead><tbody>
        {#each Object.entries(daily.byKind) as [item, amount]}<tr><td>{t(`documents.${item}`)}</td><td class="numeric">{group(fixed(item === 'credit' ? -amount : amount))}</td></tr>{:else}<tr><td colspan="2" class="empty-state">{t('journal.empty')}</td></tr>{/each}
      </tbody></table></div>
      <h2>{t('journal.payments')}</h2>
      <div class="table-wrap"><table><thead><tr><th>{t('documents.paymentMethod')}</th><th class="numeric">{t('common.amount')}</th></tr></thead><tbody>
        {#each daily.payments as payment}<tr><td>{t(hasTranslation(`journal.${payment.method}`) ? `journal.${payment.method}` : 'journal.other')}</td><td class="numeric">{group(fixed(payment.amount))}</td></tr>{:else}<tr><td colspan="2" class="empty-state">{t('journal.empty')}</td></tr>{/each}
      </tbody></table></div>
    {/if}
  {/if}
</section>