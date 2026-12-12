<script lang="ts">
  import { date as formatDate, group } from '../lib/format';
  import { printRegisterReport } from '../lib/printing';
  import { untrack } from 'svelte';
  import { Printer, RefreshCw } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t, locale } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { loadSettings, settings, setting, settingEnabled } from '../lib/settings.svelte';
  import type { Register } from '../lib/register.svelte';
  import { fixed } from '../lib/money';
  import { renderZReport, zReportData, printHtml, type RegisterReport as Report, type PrintDocument } from '../lib/print';

  let { sessionId }: { sessionId: number } = $props();
  let report = $state<Report | null>(null);
  let totals = $state<PrintDocument | null>(null);
  let loading = $state(false);
  let printing = $state(false);
  let error = $state('');
  let revision = 0;
  const allowed = $derived(can('registers.manage') || can('registers.operate'));
  const visible = $derived(allowed && !!report && (Boolean(report.session.closedAt) || (settings.loaded && !settingEnabled('registers.blindClose', true))));
  function money(value: number) { return `${group(fixed(value, Number(setting('currency.decimals', '2'))))} ${setting('currency.symbol')}`; }

  async function fetchReport(id: number): Promise<Report> {
    if (!can('registers.manage') && !can('registers.operate')) throw new Error('errors.denied');
    if (!Number.isSafeInteger(id) || id <= 0) throw new Error('errors.invalid');
    const [registers] = await Promise.all([execute<Register[]>('list_registers'), loadSettings()]);
    if (settingEnabled('registers.blindClose', true) && registers.some(item => item.openSession?.id === id)) throw new Error('errors.blindClose');
    const next = await execute<Report>('register_report', { sessionId: id });
    if (!next.session.closedAt && settingEnabled('registers.blindClose', true)) throw new Error('errors.blindClose');
    return next;
  }
  async function load(id: number) {
    const request = ++revision;
    loading = true; error = ''; report = null; totals = null;
    try {
      const next = await fetchReport(id);
      if (request !== revision) return;
      totals = zReportData(next, settings.values, locale.code).document;
      report = next;
    } catch (cause) { if (request === revision) error = formatError(cause); }
    finally { if (request === revision) loading = false; }
  }
  $effect(() => {
    const id = sessionId;
    untrack(() => { void load(id); });
    return () => { revision++; };
  });
  async function print() {
    if (loading || printing || !visible) return;
    const id = sessionId;
    const request = ++revision;
    printing = true; error = '';
    try {
      const next = await fetchReport(id);
      if (request !== revision) return;
      totals = zReportData(next, settings.values, locale.code).document;
      report = next;
      await printRegisterReport(next, settings.values, locale.code);
    } catch (cause) { if (request === revision) { report = null; totals = null; error = formatError(cause); } }
    finally { printing = false; }
  }
</script>

<section aria-label={t('registers.report')} aria-busy={loading || printing}>
  <header class="page-header"><h2>{t('registers.report')} · {t('registers.session')} {sessionId}</h2><div class="button-group"><button type="button" class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading || printing} onclick={() => void load(sessionId)}><RefreshCw size={18} /></button><button type="button" disabled={loading || printing || !visible} onclick={() => void print()}><Printer size={18} />{t('registers.printReport')}</button></div></header>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>
  {:else if visible && report && totals}
    <div class="form-grid section">
      <div>{t('print.register')}: <strong>{report.session.registerId}</strong> · <span class="badge" class:success={!!report.session.closedAt}>{t(report.session.closedAt ? 'registers.closed' : 'registers.opened')}</span></div>
      <div>{t('registers.openingFloat')}: <strong>{money(report.session.openingFloat)}</strong></div>
      <div>{t('registers.openedAt')}: {formatDate(report.session.openedAt)}<br />{t('registers.openedBy')}: {report.session.userId}</div>
      {#if report.session.closedAt}<div>{t('registers.closedAt')}: {formatDate(report.session.closedAt)}<br />{t('registers.closedBy')}: {report.session.closedBy ?? t('common.none')}</div>{/if}
    </div>
    <div class="summary-strip">
      <div class="summary-item">{t('registers.expectedCash')}<strong>{money(report.expected)}</strong></div>
      {#if report.counted !== null}<div class="summary-item">{t('registers.countedCash')}<strong>{money(report.counted)}</strong></div>{/if}
      {#if report.difference !== null}<div class="summary-item">{t('registers.difference')}<strong>{money(report.difference)}</strong></div>{/if}
    </div>
    <div class="table-wrap"><table><caption>{t('registers.sales')} / {t('registers.refunds')}</caption><thead><tr><th>{t('common.description')}</th><th class="numeric">{t('common.count')}</th><th class="numeric">{t('print.totalHt')}</th><th class="numeric">{t('print.totalTax')}</th><th class="numeric">{t('print.totalTtc')}</th></tr></thead><tbody>
      <tr><th scope="row">{t('registers.sales')}</th><td class="numeric">{report.sales.count}</td><td class="numeric">{money(report.sales.totalHt)}</td><td class="numeric">{money(report.sales.totalTax)}</td><td class="numeric">{money(report.sales.totalTtc)}</td></tr>
      <tr><th scope="row">{t('registers.refunds')}</th><td class="numeric">{report.refunds.count}</td><td class="numeric">{money(report.refunds.totalHt)}</td><td class="numeric">{money(report.refunds.totalTax)}</td><td class="numeric">{money(report.refunds.totalTtc)}</td></tr>
      <tr><th scope="row" colspan="2">{t('registers.netSales')}</th><td class="numeric">{money(totals.totalHt)}</td><td class="numeric">{money(totals.totalTax)}</td><td class="numeric">{money(totals.totalTtc)}</td></tr>
    </tbody></table></div>
    <section class="section"><h3>{t('registers.payments')}</h3><div class="table-wrap"><table><thead><tr><th>{t('common.description')}</th><th class="numeric">{t('common.amount')}</th></tr></thead><tbody>{#each report.payments as payment (payment.method)}<tr><td>{t(`print.${['cash', 'card', 'transfer', 'cheque', 'other'].includes(payment.method) ? payment.method : 'other'}`)}</td><td class="numeric">{money(payment.amount)}</td></tr>{:else}<tr><td colspan="2" class="empty-state">{t('common.empty')}</td></tr>{/each}</tbody></table></div></section>
    <section class="section"><h3>{t('registers.cashMovements')}</h3><div class="table-wrap"><table><thead><tr><th>{t('common.date')}</th><th>{t('registers.cashMove')}</th><th class="numeric">{t('registers.amount')}</th><th>{t('registers.reason')}</th><th>{t('common.user')}</th></tr></thead><tbody>{#each report.cashMovements as movement (movement.id)}<tr><td>{formatDate(movement.createdAt)}</td><td>{t(movement.kind === 'in' ? 'registers.cashIn' : 'registers.cashOut')}</td><td class="numeric">{money(movement.amount)}</td><td class="reason">{movement.reason}</td><td>{movement.userId}</td></tr>{:else}<tr><td colspan="5" class="empty-state">{t('common.empty')}</td></tr>{/each}</tbody></table></div></section>
    {#if report.session.note}<section class="section"><h3>{t('registers.note')}</h3><p class="note">{report.session.note}</p></section>{/if}
  {:else if !error}<p class="alert" role="status">{t(allowed ? 'registers.blindClose' : 'errors.denied')}</p>{/if}
</section>

<style>
  .reason { min-width: 10rem; max-width: 28rem; overflow-wrap: anywhere; }
  .note { white-space: pre-wrap; overflow-wrap: anywhere; }
  caption { padding: .65rem; text-align: start; color: var(--muted); }
</style>