<script module lang="ts">
  export interface StockProduct { threshold: number; id: number; sku: string; name: string; unit: string; stockQty: number; minStock: number; cost: number; categoryName?: string | null; active?: boolean | number }
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import { X, Save, RefreshCw } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { fixed } from '../lib/money';
  import { quantity } from '../lib/format';
  import QtyInput from '../lib/ui/QtyInput.svelte';

  let { open = $bindable(false), productId, product, ondone }: { open?: boolean; productId?: number; product?: StockProduct; ondone?: () => void } = $props();
  let element: HTMLDialogElement;
  const componentId = $props.id();
  const headingId = `${componentId}-title`;
  let target = $state<StockProduct | null>(null);
  let countedQty = $state(0);
  let reason = $state('');
  let confirmed = $state(false);
  let loading = $state(false);
  let pending = $state(false);
  let error = $state('');
  let result = $state<{ delta: number } | null>(null);
  let refreshed = $state(false);
  let revision = 0;
  const busy = $derived(loading || pending);

  async function initialize() {
    const request = ++revision;
    const id = productId ?? product?.id;
    const query = product && product.id === id ? product.sku : '';
    target = null; result = null; countedQty = 0; reason = ''; confirmed = false; refreshed = false; error = ''; loading = true;
    try {
      if (!can('stock.adjust')) throw new Error('errors.denied');
      if (!id || !Number.isSafeInteger(id) || id <= 0) throw new Error('errors.invalid');
      let offset = 0;
      while (true) {
        const response = await execute<{ rows: StockProduct[]; total: number }>('search_products', { query, includeInactive: true, categoryId: null, limit: 500, offset });
        if (request !== revision) return;
        const found = response.rows.find(item => item.id === id);
        if (found) { target = found; countedQty = Math.max(0, found.stockQty); break; }
        offset += response.rows.length;
        if (offset >= response.total || !response.rows.length) throw new Error('errors.notFound');
      }
    } catch (cause) { if (request === revision) error = formatError(cause); }
    finally { if (request === revision) loading = false; }
  }
  $effect(() => {
    if (open) { productId; product?.id; untrack(() => { void initialize(); }); }
    return () => { revision++; };
  });
  $effect(() => {
    if (!element) return;
    if (open && !element.open) element.showModal();
    else if (!open && element.open) element.close();
  });
  async function finish() {
    pending = true; error = '';
    try { await ondone?.(); refreshed = true; }
    catch (cause) { error = formatError(cause); }
    finally { pending = false; }
  }
  async function submit() {
    if (busy || result || !target || !can('stock.adjust') || !confirmed) return;
    if (!Number.isSafeInteger(countedQty) || countedQty < 0 || !reason.trim() || new TextEncoder().encode(reason.trim()).length > 2000) { error = t('errors.invalid'); return; }
    pending = true; error = '';
    try { result = await execute<{ delta: number }>('stock_adjust', { productId: target.id, countedQty, reason: reason.trim() }); }
    catch (cause) { error = formatError(cause); return; }
    finally { pending = false; }
    await finish();
  }
</script>

<dialog bind:this={element} class="dialog" aria-labelledby={headingId} aria-busy={busy} oncancel={(event) => { if (busy) event.preventDefault(); }} onclose={() => open = false}>
  <header class="dialog-header"><h2 id={headingId}>{t('stock.adjust')}</h2><button type="button" class="icon-button ghost" title={t('common.close')} aria-label={t('common.close')} disabled={busy} onclick={() => open = false}><X size={18} /></button></header>
  <form onsubmit={(event) => { event.preventDefault(); void submit(); }}>
    <div class="dialog-body">
      {#if loading}<p role="status">{t('common.loading')}</p>{/if}
      {#if error}<p class="alert error" role="alert">{error}</p>{/if}
      {#if target}<p><strong>{target.name}</strong> · {target.sku}</p>{/if}
      {#if result}<p class="alert success" role="status">{t('common.success')}</p><dl><dt>{t('stock.countedQty')}</dt><dd>{quantity(countedQty)} {target?.unit}</dd><dt>{t('stock.delta')}</dt><dd>{quantity(result.delta)} {target?.unit}</dd></dl>
      {:else if target}
        <p>{t('stock.quantity')}: <strong>{quantity(target.stockQty)} {target.unit}</strong></p>
        <div class="form-grid"><label class="field full">{t('stock.countedQty')} ({target.unit})<QtyInput bind:value={countedQty} aria-label={t('stock.countedQty')} min={0} required disabled={busy || !can('stock.adjust')} /></label><label class="field full">{t('stock.reason')}<textarea bind:value={reason} maxlength={2000} required disabled={busy || !can('stock.adjust')}></textarea></label><label class="checkbox full"><input type="checkbox" bind:checked={confirmed} required disabled={busy || !can('stock.adjust')} />{t('stock.confirmAdjust')}</label></div>
      {/if}
    </div>
    <footer class="dialog-footer"><button type="button" disabled={busy} onclick={() => open = false}>{t('common.close')}</button>
      {#if result && !refreshed}<button type="button" disabled={busy} onclick={() => void finish()}><RefreshCw size={18} />{t('common.retry')}</button>
      {:else if !result && target}<button type="submit" disabled={busy || !can('stock.adjust') || !confirmed}><Save size={18} />{t(pending ? 'common.saving' : 'stock.adjust')}</button>
      {:else if !result}<button type="button" disabled={busy} onclick={() => void initialize()}><RefreshCw size={18} />{t('common.retry')}</button>{/if}
    </footer>
  </form>
</dialog>