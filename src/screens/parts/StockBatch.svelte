<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { Search, Eraser, ClipboardCheck, ArrowLeft, Check, Equal, Plus } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { formatError } from '../../lib/errors';
  import { t } from '../../lib/i18n.svelte';
  import { can } from '../../lib/session.svelte';
  import { quantity } from '../../lib/format';
  import { parseInput } from '../../lib/ui/fixed';
  import type { StockProduct } from '../StockAdjustDialog.svelte';

  /** "set": the counted quantity replaces the stock. "add": the quantity is added (negative removes). */
  type Mode = 'set' | 'add';
  interface Category { id: number; name: string }
  const LIMIT = 500;

  let { ondone }: { ondone?: () => void } = $props();
  let mode = $state<Mode>('set');
  let query = $state('');
  let categoryId = $state<number | null>(null);
  let categories = $state<Category[]>([]);
  let rows = $state<StockProduct[]>([]);
  let total = $state(0);
  let loading = $state(false);
  let saving = $state(false);
  let error = $state('');
  let notice = $state('');
  /** What was typed per product, kept across searches so a count can be done in several passes. */
  let texts = $state<Record<number, string>>({});
  let known = $state<Record<number, StockProduct>>({});
  let fill = $state('');
  let reason = $state('');
  let reviewing = $state(false);
  let generation = 0;

  function parse(text: string): number | null | undefined {
    if (!text.trim()) return null;
    try { return parseInput(text, 3, mode === 'set' ? 0 : undefined); } catch { return undefined; }
  }
  const entries = $derived(Object.entries(texts).map(([id, text]) => ({ product: known[Number(id)], text, qty: parse(text) })).filter(entry => entry.product && entry.qty !== null));
  const invalid = $derived(entries.filter(entry => entry.qty === undefined).length);
  const changes = $derived(entries.filter((entry): entry is { product: StockProduct; text: string; qty: number } => typeof entry.qty === 'number')
    .map(entry => ({ ...entry, after: mode === 'set' ? entry.qty : entry.product.stockQty + entry.qty }))
    .filter(entry => entry.after !== entry.product.stockQty)
    .sort((a, b) => a.product.name.localeCompare(b.product.name)));
  const negative = $derived(changes.filter(entry => entry.after < 0).length);

  function after(product: StockProduct): number | null {
    const qty = parse(texts[product.id] ?? '');
    if (qty === null || qty === undefined) return null;
    return mode === 'set' ? qty : product.stockQty + qty;
  }

  async function load() {
    const request = ++generation;
    loading = true; error = '';
    try {
      const [result, nextCategories] = await Promise.all([
        execute<{ rows: StockProduct[]; total: number }>('stock_list', { query, status: 'all', categoryId, offset: 0, limit: LIMIT }),
        categories.length ? Promise.resolve(categories) : execute<Category[]>('list_categories'),
      ]);
      if (request !== generation) return;
      rows = result.rows; total = result.total; categories = nextCategories;
      for (const product of result.rows) known[product.id] = product;
    } catch (cause) { if (request === generation) { rows = []; error = formatError(cause); } }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });

  function pickMode(next: Mode) {
    if (next === mode) return;
    mode = next; texts = {}; fill = ''; reviewing = false; notice = '';
  }
  function pickCategory(id: number | null) { categoryId = id; void load(); }
  function fillShown() {
    if (parse(fill) === undefined || parse(fill) === null) return;
    for (const product of rows) texts[product.id] = fill;
  }
  function clearAll() { texts = {}; reviewing = false; }
  async function next(index: number) {
    await tick();
    document.querySelector<HTMLInputElement>(`[data-batch-index="${index + 1}"]`)?.focus();
  }

  async function apply() {
    if (saving || !changes.length || invalid || negative || !reason.trim() || !can('stock.adjust')) return;
    saving = true; error = '';
    try {
      const lines = changes.map(entry => ({ productId: entry.product.id, qty: mode === 'set' ? entry.qty : entry.after - entry.product.stockQty }));
      const result = await execute<{ changed: number; unchanged: number }>('stock_batch', { mode, reason: reason.trim(), lines });
      notice = t('stock.batchDone', { count: result.changed });
      texts = {}; known = {}; reason = ''; reviewing = false;
      await load();
      ondone?.();
    } catch (cause) { error = formatError(cause); }
    finally { saving = false; }
  }
</script>

<div class="batch">
  <p class="muted">{t('stock.batchIntro')}</p>
  <div class="segmented section" role="group" aria-label={t('stock.batchMode')}>
    <button type="button" aria-pressed={mode === 'set'} disabled={saving} onclick={() => pickMode('set')}><Equal size={17} />{t('stock.batchSet')}</button>
    <button type="button" aria-pressed={mode === 'add'} disabled={saving} onclick={() => pickMode('add')}><Plus size={17} />{t('stock.batchAdd')}</button>
  </div>
  <p class="field-help">{t(mode === 'set' ? 'stock.batchSetHint' : 'stock.batchAddHint')}</p>

  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if notice}<p class="alert success" role="status">{notice}</p>{/if}

  {#if reviewing}
    <section class="section" aria-labelledby="batch-review-title">
      <h2 id="batch-review-title">{t('stock.batchReviewTitle', { count: changes.length })}</h2>
      <div class="table-wrap"><table><thead><tr><th>{t('stock.product')}</th><th class="numeric">{t('stock.before')}</th><th class="numeric">{t('stock.after')}</th><th class="numeric">{t('stock.delta')}</th></tr></thead><tbody>
        {#each changes as entry (entry.product.id)}<tr><td><strong>{entry.product.name}</strong><span class="sub-line">{entry.product.sku}</span></td><td class="numeric">{quantity(entry.product.stockQty)} {entry.product.unit}</td><td class="numeric"><strong>{quantity(entry.after)} {entry.product.unit}</strong></td><td class="numeric" class:up={entry.after > entry.product.stockQty} class:down={entry.after < entry.product.stockQty}>{entry.after > entry.product.stockQty ? '+' : ''}{quantity(entry.after - entry.product.stockQty)}</td></tr>{/each}
      </tbody></table></div>
      <div class="actions-bar">
        <label class="field grow">{t('stock.reason')}<input bind:value={reason} maxlength={2000} required placeholder={t(mode === 'set' ? 'stock.batchReasonSet' : 'stock.batchReasonAdd')} disabled={saving} /></label>
        <button type="button" disabled={saving} onclick={() => reviewing = false}><ArrowLeft size={18} />{t('stock.batchBack')}</button>
        <button type="button" class="primary" disabled={saving || !reason.trim() || !can('stock.adjust')} onclick={() => void apply()}><Check size={18} />{t(saving ? 'common.saving' : 'stock.batchApply', { count: changes.length })}</button>
      </div>
    </section>
  {:else}
    <form class="toolbar" onsubmit={(event) => { event.preventDefault(); void load(); }}>
      <div class="search-field grow"><Search size={18} /><input type="search" aria-label={t('stock.search')} placeholder={t('stock.search')} bind:value={query} oninput={() => void load()} /></div>
    </form>
    {#if categories.length}<div class="pill-row section" role="group" aria-label={t('products.category')}>
      <button type="button" class="pill" aria-pressed={categoryId === null} onclick={() => pickCategory(null)}>{t('stock.allCategories')}</button>
      {#each categories as category (category.id)}<button type="button" class="pill" aria-pressed={categoryId === category.id} onclick={() => pickCategory(category.id)}>{category.name}</button>{/each}
    </div>{/if}
    <div class="fill-row">
      <label class="field">{t(mode === 'set' ? 'stock.batchFillSet' : 'stock.batchFillAdd')}<input bind:value={fill} inputmode="decimal" dir="ltr" placeholder="0" /></label>
      <button type="button" disabled={!rows.length || parse(fill) === null || parse(fill) === undefined} onclick={fillShown}>{t('stock.batchFill', { count: rows.length })}</button>
      <button type="button" class="ghost" disabled={!Object.keys(texts).length} onclick={clearAll}><Eraser size={17} />{t('stock.batchClear')}</button>
    </div>
    {#if total > rows.length}<p class="alert warning" role="status">{t('stock.batchTooMany', { shown: rows.length, total })}</p>{/if}
    {#if loading && !rows.length}<p role="status">{t('common.loading')}</p>{:else}
      <div class="table-wrap"><table class="batch-table"><thead><tr><th>{t('stock.product')}</th><th class="numeric">{t('stock.inStock')}</th><th class="entry">{t(mode === 'set' ? 'stock.countedQty' : 'stock.batchQtyToAdd')}</th><th class="numeric">{t('stock.after')}</th></tr></thead><tbody>
        {#each rows as product, index (product.id)}{@const result = after(product)}{@const bad = parse(texts[product.id] ?? '') === undefined}<tr class:changed={result !== null && result !== product.stockQty}>
          <td><strong>{product.name}</strong><span class="sub-line">{[product.sku, product.categoryName].filter(Boolean).join(' · ')}</span></td>
          <td class="numeric">{quantity(product.stockQty)} {product.unit}</td>
          <td class="entry"><input data-batch-index={index} value={texts[product.id] ?? ''} inputmode="decimal" dir="ltr" aria-label={`${t(mode === 'set' ? 'stock.countedQty' : 'stock.batchQtyToAdd')} ${product.name}`} aria-invalid={bad} placeholder={mode === 'set' ? quantity(product.stockQty) : '0'}
            oninput={(event) => { texts[product.id] = event.currentTarget.value; notice = ''; }}
            onkeydown={(event) => { if (event.key === 'Enter') { event.preventDefault(); void next(index); } }} />
            {#if bad}<span class="field-error">{t('errors.invalidQuantity')}</span>{/if}</td>
          <td class="numeric">{#if result !== null}<strong class:negative={result < 0}>{quantity(result)} {product.unit}</strong>{:else}<span class="muted">—</span>{/if}</td>
        </tr>{:else}<tr><td colspan="4" class="empty-state">{t('stock.noProducts')}</td></tr>{/each}
      </tbody></table></div>
    {/if}
    <div class="actions-bar sticky">
      <span>{t('stock.batchPending', { count: changes.length })}{#if invalid} · <span class="text-danger">{t('stock.batchInvalid', { count: invalid })}</span>{/if}{#if negative} · <span class="text-danger">{t('stock.batchNegative', { count: negative })}</span>{/if}</span>
      <button type="button" class="primary" disabled={!changes.length || invalid > 0 || negative > 0 || !can('stock.adjust')} onclick={() => { reviewing = true; notice = ''; }}><ClipboardCheck size={18} />{t('stock.batchReview')}</button>
    </div>
  {/if}
</div>

<style>
  .grow { flex: 1; }
  .fill-row { display: flex; flex-wrap: wrap; align-items: flex-end; gap: .6rem; margin-block: .75rem; }
  .fill-row .field { max-width: 14rem; }
  .batch-table td { vertical-align: middle; }
  .entry { width: 11rem; }
  .entry input { width: 100%; text-align: end; }
  tr.changed { background: color-mix(in srgb, var(--primary) 7%, transparent); }
  .negative, .down, .text-danger { color: var(--danger); }
  .up { color: var(--success); }
  .actions-bar { display: flex; flex-wrap: wrap; align-items: flex-end; justify-content: flex-end; gap: .75rem; margin-top: 1rem; }
  .actions-bar > span { margin-inline-end: auto; align-self: center; font-weight: 600; }
  .actions-bar.sticky { position: sticky; bottom: 0; z-index: 5; padding: .75rem 1rem; background: var(--surface); border: 1px solid var(--border); border-radius: var(--radius-lg); box-shadow: var(--shadow); }
  .segmented button { display: inline-flex; align-items: center; gap: .35rem; }
</style>
