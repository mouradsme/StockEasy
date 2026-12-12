<script lang="ts">
  import { date as formatDate, group } from '../lib/format';
  import { untrack } from 'svelte';
  import { X, Lock, RefreshCw } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can, session } from '../lib/session.svelte';
  import { register, refreshRegister, type Register, type OpenSession } from '../lib/register.svelte';
  import { loadSettings, setting, settingEnabled } from '../lib/settings.svelte';
  import { fixed } from '../lib/money';
  import type { RegisterReport } from '../lib/print';
  import MoneyInput from '../lib/ui/MoneyInput.svelte';

  let { open = $bindable(false), sessionId, ondone }: { open?: boolean; sessionId?: number; ondone?: () => void } = $props();
  let element: HTMLDialogElement;
  const componentId = $props.id();
  const headingId = `${componentId}-title`;
  let target = $state<OpenSession | null>(null);
  let countedCash = $state(0);
  let note = $state('');
  let expected = $state<number | null>(null);
  let confirmed = $state(false);
  let loading = $state(false);
  let pending = $state(false);
  let error = $state('');
  let refreshed = $state(false);
  let result = $state<{ expected: number; counted: number; difference: number } | null>(null);
  let revision = 0;
  const busy = $derived(loading || pending);
  const allowed = $derived(can('registers.operate') && !!target && (target.userId === session.user?.userId || can('registers.manage')));
  const blind = $derived(settingEnabled('registers.blindClose', true));
  function money(value: number) { return `${group(fixed(value, Number(setting('currency.decimals', '2'))))} ${setting('currency.symbol')}`; }

  async function initialize() {
    const request = ++revision;
    const id = sessionId ?? register.current?.id;
    target = null; result = null; expected = null; countedCash = 0; note = ''; confirmed = false; refreshed = false; error = ''; loading = true;
    try {
      if (!can('registers.operate')) throw new Error('errors.denied');
      const [registers] = await Promise.all([execute<Register[]>('list_registers'), loadSettings()]);
      if (request !== revision) return;
      const current = registers.find(item => item.openSession?.id === id)?.openSession;
      if (!current) throw new Error('errors.registerClosed');
      if (current.userId !== session.user?.userId && !can('registers.manage')) throw new Error('errors.denied');
      if (!settingEnabled('registers.blindClose', true)) {
        const report = await execute<RegisterReport>('register_report', { sessionId: current.id });
        if (request !== revision) return;
        if (report.session.closedAt) throw new Error('errors.registerClosed');
        expected = report.expected;
      }
      target = current;
    } catch (cause) { if (request === revision) error = formatError(cause); }
    finally { if (request === revision) loading = false; }
  }
  $effect(() => {
    if (open) { sessionId; untrack(() => { void initialize(); }); }
    return () => { revision++; };
  });
  $effect(() => {
    if (!element) return;
    if (open && !element.open) element.showModal();
    else if (!open && element.open) element.close();
  });
  async function finish() {
    pending = true; error = '';
    try { await refreshRegister(); await ondone?.(); refreshed = true; }
    catch (cause) { error = formatError(cause); }
    finally { pending = false; }
  }
  async function submit() {
    if (busy || result || !allowed || !target || !confirmed) return;
    if (!Number.isSafeInteger(countedCash) || countedCash < 0 || new TextEncoder().encode(note).length > 10000) { error = t('errors.invalid'); return; }
    pending = true; error = '';
    try { result = await execute<{ expected: number; counted: number; difference: number }>('register_close', { sessionId: target.id, countedCash, note }); }
    catch (cause) { error = formatError(cause); return; }
    finally { pending = false; }
    await finish();
  }
</script>

<dialog bind:this={element} class="dialog" aria-labelledby={headingId} aria-busy={busy} oncancel={(event) => { if (busy) event.preventDefault(); }} onclose={() => open = false}>
  <header class="dialog-header"><h2 id={headingId}>{t('registers.close')}</h2><button type="button" class="icon-button ghost" title={t('common.close')} aria-label={t('common.close')} disabled={busy} onclick={() => open = false}><X size={18} /></button></header>
  <form onsubmit={(event) => { event.preventDefault(); void submit(); }}>
    <div class="dialog-body">
      {#if loading}<p role="status">{t('common.loading')}</p>{/if}
      {#if error}<p class="alert error" role="alert">{error}</p>{/if}
      {#if result}
        <p class="alert success" role="status">{t('registers.closed')} · {t('registers.session')} {target?.id}</p>
        <dl><dt>{t('registers.expectedCash')}</dt><dd>{money(result.expected)}</dd><dt>{t('registers.countedCash')}</dt><dd>{money(result.counted)}</dd><dt>{t('registers.difference')}</dt><dd>{money(result.difference)}</dd></dl>
      {:else if target}
        <p>{t('registers.session')} {target.id} · {t('registers.openedAt')}: {formatDate(target.openedAt)}</p>
        {#if blind}<p class="alert" role="status">{t('registers.blindClose')}</p>{:else if expected !== null}<p>{t('registers.expectedCash')}: <strong>{money(expected)}</strong></p>{/if}
        <div class="form-grid">
          <label class="field full">{t('registers.countedCash')} ({setting('currency.symbol')})<MoneyInput bind:value={countedCash} aria-label={t('registers.countedCash')} decimals={Number(setting('currency.decimals', '2'))} min={0} required disabled={busy || !allowed} /></label>
          <label class="field full">{t('registers.note')}<textarea bind:value={note} maxlength={10000} disabled={busy || !allowed}></textarea></label>
          <label class="checkbox full"><input type="checkbox" bind:checked={confirmed} required disabled={busy || !allowed} />{t('registers.confirmClose')}</label>
        </div>
      {/if}
    </div>
    <footer class="dialog-footer"><button type="button" disabled={busy} onclick={() => open = false}>{t('common.close')}</button>
      {#if result && !refreshed}<button type="button" disabled={busy} onclick={() => void finish()}><RefreshCw size={18} />{t('common.retry')}</button>
      {:else if !result && target}<button class="primary" type="submit" disabled={busy || !allowed || !confirmed}><Lock size={18} />{t(pending ? 'common.saving' : 'registers.close')}</button>
      {:else if !result}<button type="button" disabled={busy} onclick={() => void initialize()}><RefreshCw size={18} />{t('common.retry')}</button>{/if}
    </footer>
  </form>
</dialog>