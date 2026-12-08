<script lang="ts">
  import { untrack } from 'svelte';
  import { X, Unlock, RefreshCw } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { register, refreshRegister } from '../lib/register.svelte';
  import { loadSettings, setting } from '../lib/settings.svelte';
  import MoneyInput from '../lib/ui/MoneyInput.svelte';

  let { open = $bindable(false), registerId, ondone }: { open?: boolean; registerId?: number; ondone?: () => void } = $props();
  let element: HTMLDialogElement;
  const componentId = $props.id();
  const headingId = `${componentId}-title`;
  let openingFloat = $state(0);
  let pending = $state(false);
  let loading = $state(false);
  let ready = $state(false);
  let error = $state('');
  let result = $state<{ sessionId: number } | null>(null);
  let revision = 0;
  const busy = $derived(pending || loading);

  async function initialize() {
    const request = ++revision;
    openingFloat = 0; result = null; error = ''; ready = false; loading = true;
    try { await loadSettings(); if (request === revision) ready = true; }
    catch (cause) { if (request === revision) error = formatError(cause); }
    finally { if (request === revision) loading = false; }
  }
  $effect(() => {
    if (open) { registerId; untrack(() => { void initialize(); }); }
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
    if (busy || result || !ready || !can('registers.operate')) return;
    const id = registerId ?? register.id;
    if (!id) { error = t('errors.registerRequired'); return; }
    if (!Number.isSafeInteger(openingFloat) || openingFloat < 0) { error = t('errors.invalid'); return; }
    pending = true; error = '';
    try { result = await execute<{ sessionId: number }>('register_open', { registerId: id, openingFloat }); }
    catch (cause) { error = formatError(cause); return; }
    finally { pending = false; }
    await finish();
  }
</script>

<dialog bind:this={element} class="dialog" aria-labelledby={headingId} aria-busy={busy} oncancel={(event) => { if (busy) event.preventDefault(); }} onclose={() => open = false}>
  <header class="dialog-header"><h2 id={headingId}>{t('registers.open')}</h2><button type="button" class="icon-button ghost" title={t('common.close')} aria-label={t('common.close')} disabled={busy} onclick={() => open = false}><X size={18} /></button></header>
  <form onsubmit={(event) => { event.preventDefault(); void submit(); }}>
    <div class="dialog-body">
      {#if loading}<p role="status">{t('common.loading')}</p>{/if}
      {#if error}<p class="alert error" role="alert">{error}</p>{/if}
      {#if !can('registers.operate')}<p class="alert error" role="alert">{t('errors.denied')}</p>{/if}
      {#if result}<p class="alert success" role="status">{t('common.success')} · {t('registers.session')} {result.sessionId}</p>
      {:else if ready}<label class="field">{t('registers.openingFloat')} ({setting('currency.symbol')})<MoneyInput bind:value={openingFloat} aria-label={t('registers.openingFloat')} decimals={Number(setting('currency.decimals', '2'))} min={0} required disabled={busy || !can('registers.operate')} /></label>{/if}
    </div>
    <footer class="dialog-footer"><button type="button" disabled={busy} onclick={() => open = false}>{t('common.close')}</button>
      {#if result}<button type="button" disabled={busy} onclick={() => void finish()}><RefreshCw size={18} />{t('common.retry')}</button>
      {:else if ready}<button class="primary" type="submit" disabled={busy || !can('registers.operate')}><Unlock size={18} />{t(pending ? 'common.saving' : 'registers.open')}</button>
      {:else}<button type="button" disabled={busy} onclick={() => void initialize()}><RefreshCw size={18} />{t('common.retry')}</button>{/if}
    </footer>
  </form>
</dialog>