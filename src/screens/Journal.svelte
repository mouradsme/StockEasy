<script lang="ts">
  import DateInput from '../lib/ui/DateInput.svelte';
  import { displayDate } from '../lib/dates';
  import { date as formatDate, money } from '../lib/format';
  import { ChevronLeft, ChevronRight, CalendarDays, TrendingUp, Undo2, Wallet, Receipt, Search, X } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t, hasTranslation, locale } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';

  type Period = 'day' | 'week' | 'month' | 'custom';
  interface Summary { count: number; totalHt: number; totalTax: number; totalTtc: number; sales: number; refunds: number; byKind: Record<string, number>; payments: { method: string; amount: number }[] }
  interface Row { id: number; kind: string; number: string; date: string; customerName: string | null; userId: number; userName: string | null; totalHt: number; totalTax: number; totalTtc: number; paid: number }
  const kinds = ['ticket', 'delivery', 'invoice', 'credit'];
  const iso = (value: Date) => `${value.getFullYear()}-${String(value.getMonth() + 1).padStart(2, '0')}-${String(value.getDate()).padStart(2, '0')}`;
  const parse = (value: string) => { const [year, month, day] = value.split('-').map(Number); return new Date(year, month - 1, day); };
  const today = iso(new Date());
  let period = $state<Period>('day');
  let anchor = $state(today);
  let customFrom = $state(today);
  let customTo = $state(today);
  let kind = $state('');
  let query = $state('');
  const searching = $derived(query.trim() !== '');
  let rows = $state<Row[]>([]);
  let summary = $state<Summary | null>(null);
  let pending = $state(false);
  let error = $state('');
  let revision = 0;

  /** First day of the week for the interface language (Saturday in Arabic, Monday in French). */
  function weekStart(): number {
    try { const info = (new Intl.Locale(locale.code) as Intl.Locale & { weekInfo?: { firstDay: number }; getWeekInfo?: () => { firstDay: number } }); return ((info.getWeekInfo?.() ?? info.weekInfo)?.firstDay ?? 1) % 7; }
    catch { return 1; }
  }
  const range = $derived.by(() => {
    if (period === 'custom') return { from: customFrom, to: customTo };
    const day = parse(anchor);
    if (period === 'day') return { from: anchor, to: anchor };
    if (period === 'week') {
      const start = new Date(day); start.setDate(day.getDate() - ((day.getDay() - weekStart() + 7) % 7));
      const end = new Date(start); end.setDate(start.getDate() + 6);
      return { from: iso(start), to: iso(end) };
    }
    return { from: iso(new Date(day.getFullYear(), day.getMonth(), 1)), to: iso(new Date(day.getFullYear(), day.getMonth() + 1, 0)) };
  });
  const label = $derived.by(() => {
    const language = locale.code === 'ar' ? 'ar-DZ' : locale.code;
    const from = parse(range.from); const to = parse(range.to);
    if (period === 'day') return `${new Intl.DateTimeFormat(language, { weekday: 'long' }).format(from)} ${displayDate(from)}`;
    if (period === 'month') return new Intl.DateTimeFormat(language, { month: 'long', year: 'numeric' }).format(from);
    return t('journal.fromTo', { from: displayDate(from), to: displayDate(to) });
  });
  const isCurrent = $derived(period !== 'custom' && range.from <= today && today <= range.to);

  function shift(direction: 1 | -1) {
    const day = parse(anchor);
    if (period === 'day') day.setDate(day.getDate() + direction);
    else if (period === 'week') day.setDate(day.getDate() + 7 * direction);
    else day.setMonth(day.getMonth() + direction, 1);
    anchor = iso(day);
  }
  function choose(next: Period) {
    if (next === 'custom') { customFrom = range.from; customTo = range.to; }
    period = next;
  }

  async function load(from: string, to: string, selected: string, search: string) {
    const request = ++revision;
    pending = true; error = '';
    try {
      if (from > to) throw new Error('errors.invalidDate');
      const result = await execute<{ rows: Row[]; summary: Summary }>('sales_journal', { from, to, kinds: selected ? [selected] : null, userId: null, search: search || null });
      if (request === revision) { rows = result.rows; summary = result.summary; }
    } catch (cause) { if (request === revision) { error = formatError(cause); rows = []; summary = null; } }
    finally { if (request === revision) pending = false; }
  }
  $effect(() => {
    const { from, to } = range; const selected = kind; const search = query.trim();
    if (can('journal.view')) void load(from, to, selected, search);
    return () => { revision++; };
  });
  function methodLabel(method: string) { return t(hasTranslation(`journal.${method}`) ? `journal.${method}` : 'journal.other'); }
</script>

<section class="page" aria-busy={pending}>
  {#if !can('journal.view')}<p class="alert error" role="alert">{t('errors.denied')}</p>
  {:else}
    <div class="search-field section"><Search size={18} /><input autocomplete="off" aria-label={t('journal.search')} placeholder={t('journal.search')} maxlength={200} bind:value={query} />{#if query}<button type="button" class="icon-button ghost" aria-label={t('common.clear')} title={t('common.clear')} onclick={() => query = ''}><X size={16} /></button>{/if}</div>
    {#if searching}<p class="muted">{t('journal.searchAll')}</p>{:else}
    <div class="pill-row section" role="group" aria-label={t('journal.period')}>
      {#each ['day', 'week', 'month', 'custom'] as const as item}<button type="button" class="pill" aria-pressed={period === item} onclick={() => choose(item)}>{t(`journal.period_${item}`)}</button>{/each}
    </div>
    {#if period === 'custom'}
      <div class="toolbar section">
        <label class="field">{t('common.from')}<DateInput bind:value={customFrom} max={customTo} required /></label>
        <label class="field">{t('common.to')}<DateInput bind:value={customTo} min={customFrom} required /></label>
      </div>
    {:else}
      <div class="navigator section">
        <button type="button" class="row-action" aria-label={t(`journal.previous_${period}`)} onclick={() => shift(-1)}><ChevronLeft size={20} />{t(`journal.previous_${period}`)}</button>
        <div class="period-label"><CalendarDays size={20} /><strong>{label}</strong></div>
        <button type="button" class="row-action" aria-label={t(`journal.next_${period}`)} onclick={() => shift(1)}>{t(`journal.next_${period}`)}<ChevronRight size={20} /></button>
        {#if !isCurrent}<button type="button" class="primary" onclick={() => anchor = today}>{t(`journal.back_${period}`)}</button>{/if}
      </div>
    {/if}
    {/if}
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}
    {#if summary}
      <div class="tone-cards" aria-label={t('journal.summary')}>
        <div class="tone-card success"><span class="tone-icon"><TrendingUp size={22} /></span><span class="tone-text"><span>{t('journal.sales')}</span><strong>{money(summary.sales)}</strong><small>{t('journal.operations', { count: summary.count })}</small></span></div>
        <div class="tone-card danger"><span class="tone-icon"><Undo2 size={22} /></span><span class="tone-text"><span>{t('journal.refunds')}</span><strong>{money(summary.refunds)}</strong><small>{t('journal.refundsHint')}</small></span></div>
        <div class="tone-card neutral"><span class="tone-icon"><Wallet size={22} /></span><span class="tone-text"><span>{t('journal.netSales')}</span><strong>{money(summary.totalTtc)}</strong><small>{t('journal.taxLine', { ht: money(summary.totalHt), tax: money(summary.totalTax) })}</small></span></div>
      </div>
      {#if summary.payments.length}<div class="payments section" aria-label={t('journal.payments')}><span class="pill-label">{t('journal.received')}</span>{#each summary.payments as payment}<span class="tone-pill neutral">{methodLabel(payment.method)} <strong>{money(payment.amount)}</strong></span>{/each}</div>{/if}
    {/if}
    <div class="pill-row section" role="group" aria-label={t('journal.kind')}>
      <button type="button" class="pill" aria-pressed={kind === ''} onclick={() => kind = ''}>{t('journal.allKinds')}</button>
      {#each kinds as item}<button type="button" class="pill" aria-pressed={kind === item} onclick={() => kind = item}>{t(`journal.kinds_${item}`)}</button>{/each}
    </div>
    <div class="table-wrap"><table>
      <thead><tr><th>{t('journal.date')}</th><th>{t('journal.kind')}</th><th>{t('journal.number')}</th><th>{t('journal.customer')}</th><th>{t('journal.seller')}</th><th class="numeric">{t('journal.amount')}</th><th class="numeric">{t('journal.paidColumn')}</th></tr></thead>
      <tbody>{#each rows as row (row.id)}
        {@const credit = row.kind === 'credit'}
        <tr class={credit ? 'bar-danger' : 'bar-success'}><td class="nowrap">{formatDate(row.date)}</td><td>{#if credit}<span class="tone-pill danger"><Undo2 size={15} />{t('documents.credit')}</span>{:else}<span class="kind"><Receipt size={15} />{t(`documents.${row.kind}`)}</span>{/if}</td><td><strong>{row.number}</strong></td><td>{row.customerName ?? t('pos.walkIn')}</td><td>{row.userName ?? '—'}</td><td class="numeric amount" class:negative={credit}>{credit ? '−' : ''}{money(row.totalTtc)}</td><td class="numeric">{#if row.paid >= row.totalTtc}<span class="paid">✓ {t('journal.fullyPaid')}</span>{:else}{money(row.paid)}<span class="sub-line">{t('journal.leftToPay', { amount: money(row.totalTtc - row.paid) })}</span>{/if}</td></tr>
      {:else}<tr><td colspan="7" class="empty-state">{t(pending ? 'common.loading' : searching ? 'journal.noMatch' : 'journal.empty')}</td></tr>{/each}</tbody>
    </table></div>
  {/if}
</section>

<style>
  .navigator { display: flex; align-items: center; gap: .75rem; flex-wrap: wrap; }
  .period-label { display: flex; align-items: center; gap: .5rem; flex: 1; justify-content: center; min-width: 14rem; font-size: 1.2rem; text-transform: capitalize; }
  .tone-cards div.tone-card { display: flex; align-items: center; }
  .tone-card.neutral { border-color: var(--border); background: var(--surface); }
  .tone-card.neutral .tone-icon { background: var(--primary); }
  .tone-card.neutral strong { color: var(--text); }
  .payments { display: flex; flex-wrap: wrap; gap: .5rem; align-items: center; }
  .kind { display: inline-flex; gap: .35rem; align-items: center; }
  .amount { font-weight: 700; white-space: nowrap; }
  .negative { color: var(--danger); }
  .paid { color: var(--success); font-weight: 600; white-space: nowrap; }
</style>
