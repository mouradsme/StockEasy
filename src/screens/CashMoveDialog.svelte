<script lang="ts">
  import { untrack } from 'svelte';
  import { X, ArrowDownToLine, ArrowUpFromLine, RefreshCw } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can, session } from '../lib/session.svelte';
  import { register, refreshRegister, type Register, type OpenSession } from '../lib/register.svelte';
  import { loadSettings, setting } from '../lib/settings.svelte';
  import MoneyInput from '../lib/ui/MoneyInput.svelte';

  let { open = $bindable(false), sessionId, ondone }: { open?: boolean; sessionId?: number; ondone?: () => void } = $props();
  let element: HTMLDialogElement;
  const componentId = $props.id();
  const headingId = `${componentId}-title`;
  let target = $state<OpenSession | null>(null);
  let kind = $state<'in' | 'out'>('in');
  let amount = $state(0);
  let reason = $state('');
  let loading = $state(false);
  let pending = $state(false);
  let error = $state('');
  let result = $state<{ id: number } | null>(null);
  let revision = 0;
  const busy = $derived(loading || pending);
  const allowed = $derived(can('registers.operate') && !!target && (target.userId === session.user?.userId || can('registers.manage')));

  async function initialize() {
    const request = ++revision;
    const id = sessionId ?? register.current?.id;
    target = null; result = null; kind = 'in'; amount = 0; reason = ''; error = ''; loading = true;
    try {
      if (!can('registers.operate')) throw new Error('errors.denied');
      const [registers] = await Promise.all([execute<Register[]>('list_registers'), loadSettings()]);
      if (request !== revision) return;
      const current = registers.find(item => item.openSession?.id === id)?.openSession;
      if (!current) throw new Error('errors.registerClosed');
      if (current.userId !== session.user?.userId && !can('registers.manage')) throw new Error('errors.denied');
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
    try { await refreshRegister(); await ondone?.(); open = false; }
    catch (cause) { error = formatError(cause); }
    finally { pending = false; }
  }
  async function submit() {
    if (busy || result || !allowed || !target) return;
    if (!Number.isSafeInteger(amount) || amount <= 0 || !reason.trim() || new TextEncoder().encode(reason.trim()).length > 2000) { error = t('errors.invalid'); return; }
    pending = true; error = '';
    try { result = await execute<{ id: number }>('cash_move', { sessionId: target.id, kind, amount, reason: reason.trim() }); }
    catch (cause) { error = formatError(cause); return; }
    finally { pending = false; }
    await finish();
  }
</script>

<dialog bind:this={element} class="dialog" aria-labelledby={headingId} aria-busy={busy} oncancel={(event) => { if (busy) event.preventDefault(); }} onclose={() => open = false}>
  <header class="dialog-header"><h2 id={headingId}>{t('registers.cashMove')}</h2><button type="button" class="icon-button ghost" title={t('common.close')} aria-label={t('common.close')} disabled={busy} onclick={() => open = false}><X size={18} /></button></header>
  <form onsubmit={(event) => { event.preventDefault(); void submit(); }}>
    <div class="dialog-body">
      {#if loading}<p role="status">{t('common.loading')}</p>{/if}
      {#if error}<p class="alert error" role="alert">{error}</p>{/if}
      {#if result}<p class="alert success" role="status">{t('common.success')} · {t('common.reference')}: {result.id}</p>
      {:else if target}
        <p>{t('registers.session')} {target.id}</p>
        <div class="segmented" role="group" aria-label={t('registers.cashMove')}><button type="button" aria-pressed={kind === 'in'} disabled={busy} onclick={() => kind = 'in'}><ArrowDownToLine size={18} />{t('registers.cashIn')}</button><button type="button" aria-pressed={kind === 'out'} disabled={busy} onclick={() => kind = 'out'}><ArrowUpFromLine size={18} />{t('registers.cashOut')}</button></div>
        <div class="form-grid section">
          <label class="field full">{t('registers.amount')} ({setting('currency.symbol')})<MoneyInput bind:value={amount} aria-label={t('registers.amount')} decimals={Number(setting('currency.decimals', '2'))} min={1} required disabled={busy || !allowed} /></label>
          <label class="field full">{t('registers.reason')}<textarea bind:value={reason} maxlength={2000} required disabled={busy || !allowed}></textarea></label>
        </div>
      {/if}
    </div>
    <footer class="dialog-footer"><button type="button" disabled={busy} onclick={() => open = false}>{t('common.close')}</button>
      {#if result}<button type="button" disabled={busy} onclick={() => void finish()}><RefreshCw size={18} />{t('common.retry')}</button>
      {:else if target}<button class="primary" type="submit" disabled={busy || !allowed}>{#if kind === 'in'}<ArrowDownToLine size={18} />{:else}<ArrowUpFromLine size={18} />{/if}{t(pending ? 'common.saving' : kind === 'in' ? 'registers.cashIn' : 'registers.cashOut')}</button>
      {:else}<button type="button" disabled={busy} onclick={() => void initialize()}><RefreshCw size={18} />{t('common.retry')}</button>{/if}
    </footer>
  </form>
</dialog>