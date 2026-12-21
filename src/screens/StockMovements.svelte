<script lang="ts">
  import DateInput from '../lib/ui/DateInput.svelte';
  import { date as formatDate, quantity } from '../lib/format';
  import { onMount } from 'svelte';
  import { ChevronLeft, ChevronRight, Search, ArrowDownToLine, ArrowUpFromLine, X } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t, hasTranslation } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';

  type Direction = 'in' | 'out' | null;
  interface Category { id: number; name: string }
  interface Movement { id: number; productId: number; sku: string; name: string; unit: string; documentId: number | null; reference: string | null; kind: string; qty: number; reason: string; userId: number; userName: string | null; createdAt: string }
  let rows = $state<Movement[]>([]);
  let categories = $state<Category[]>([]);
  let categoryId = $state<number | null>(null);
  let direction = $state<Direction>(null);
  let counts = $state({ in: 0, out: 0 });
  let total = $state(0);
  let offset = $state(0);
  const limit = 25;
  let query = $state('');
  let from = $state('');
  let to = $state('');
  let loading = $state(false);
  let error = $state('');
  let generation = 0;
  const filtered = $derived(!!query || !!from || !!to || categoryId !== null || direction !== null);

  async function load(reset = false) {
    if (reset) offset = 0;
    const request = ++generation;
    loading = true; error = '';
    try {
      if (!can('stock.view')) throw new Error('errors.denied');
      if (from && to && from > to) throw new Error('errors.invalidDate');
      const [result, nextCategories] = await Promise.all([
        execute<{ rows: Movement[]; total: number; counts: { in: number; out: number } }>('stock_movements', { query, categoryId, direction, from: from || null, to: to || null, offset, limit }),
        execute<Category[]>('list_categories'),
      ]);
      if (request !== generation) return;
      if (offset > 0 && offset >= result.total) { offset = Math.max(0, Math.floor((result.total - 1) / limit) * limit); await load(); return; }
      rows = result.rows; total = result.total; counts = result.counts; categories = nextCategories;
    } catch (cause) { if (request === generation) { rows = []; error = formatError(cause); } }
    finally { if (request === generation) loading = false; }
  }
  function show(next: Direction) { direction = direction === next ? null : next; void load(true); }
  function clearFilters() { query = ''; from = ''; to = ''; categoryId = null; direction = null; void load(true); }
  function kindLabel(kind: string) { return t(hasTranslation(`stock.kind_${kind}`) ? `stock.kind_${kind}` : 'common.none'); }
  onMount(() => { void load(); return () => { generation++; }; });
</script>

<section aria-label={t('stock.movements')}>
  <div class="tone-cards">
    <button type="button" class="tone-card success" aria-pressed={direction === 'in'} onclick={() => show('in')}><span class="tone-icon"><ArrowDownToLine size={24} /></span><span class="tone-text"><span>{t('stock.entries')}</span><strong>{counts.in}</strong><small>{t('stock.entriesHint')}</small></span></button>
    <button type="button" class="tone-card danger" aria-pressed={direction === 'out'} onclick={() => show('out')}><span class="tone-icon"><ArrowUpFromLine size={24} /></span><span class="tone-text"><span>{t('stock.exits')}</span><strong>{counts.out}</strong><small>{t('stock.exitsHint')}</small></span></button>
  </div>
  <form class="toolbar" onsubmit={(event) => { event.preventDefault(); void load(true); }}>
    <div class="search-field grow"><Search size={18} /><input type="search" aria-label={t('stock.search')} placeholder={t('stock.search')} bind:value={query} oninput={() => void load(true)} /></div>
    <label class="field">{t('common.from')}<DateInput bind:value={from} max={to || undefined} onchange={() => void load(true)} /></label>
    <label class="field">{t('common.to')}<DateInput bind:value={to} min={from || undefined} onchange={() => void load(true)} /></label>
    {#if filtered}<button type="button" class="align-end" onclick={clearFilters}><X size={17} />{t('stock.clearFilters')}</button>{/if}
  </form>
  {#if categories.length}<div class="pill-row section" role="group" aria-label={t('products.category')}>
    <button type="button" class="pill" aria-pressed={categoryId === null} onclick={() => { categoryId = null; void load(true); }}>{t('stock.allCategories')}</button>
    {#each categories as category (category.id)}<button type="button" class="pill" aria-pressed={categoryId === category.id} onclick={() => { categoryId = category.id; void load(true); }}>{category.name}</button>{/each}
  </div>{/if}
  {#if direction}<p class="filter-note section"><span class:text-success={direction === 'in'} class:text-danger={direction === 'out'}>{t(direction === 'in' ? 'stock.onlyEntries' : 'stock.onlyExits')}</span><button type="button" class="small" onclick={() => show(direction)}>{t('stock.showAllMoves')}</button></p>{/if}
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if loading && !rows.length}<p role="status">{t('common.loading')}</p>{:else if !error}<div class="table-wrap section"><table class="moves"><thead><tr><th>{t('common.date')}</th><th>{t('stock.product')}</th><th>{t('stock.kind')}</th><th>{t('common.quantity')}</th><th>{t('stock.why')}</th><th>{t('stock.by')}</th></tr></thead><tbody>
    {#each rows as movement (movement.id)}<tr class={movement.qty > 0 ? 'bar-success' : 'bar-danger'}>
      <td class="nowrap">{formatDate(movement.createdAt)}</td>
      <td><strong>{movement.name}</strong><span class="sub-line">{movement.sku}</span></td>
      <td>{kindLabel(movement.kind)}</td>
      <td><span class="tone-pill {movement.qty > 0 ? 'success' : 'danger'}">{#if movement.qty > 0}<ArrowDownToLine size={16} />{:else}<ArrowUpFromLine size={16} />{/if}<strong>{movement.qty > 0 ? '+' : '−'}{quantity(Math.abs(movement.qty))}</strong> {movement.unit}</span></td>
      <td class="reason">{#if movement.reference}<strong>{movement.reference}</strong>{/if}{#if movement.reason}<span class:sub-line={!!movement.reference}>{movement.reason}</span>{/if}{#if !movement.reference && !movement.reason}<span class="muted">—</span>{/if}</td>
      <td>{movement.userName ?? '—'}</td>
    </tr>{:else}<tr><td colspan="6" class="empty-state">{t(filtered ? 'stock.noMovesFilter' : 'stock.empty')}</td></tr>{/each}
  </tbody></table></div><footer class="pagination"><span>{t('common.results', { count: total })}</span><div class="button-group"><button type="button" class="row-action" aria-label={t('common.previous')} disabled={offset === 0} onclick={() => { offset -= limit; void load(); }}><ChevronLeft size={18} />{t('common.previous')}</button><span>{t('common.pageOf', { page: Math.floor(offset / limit) + 1, total: Math.max(1, Math.ceil(total / limit)) })}</span><button type="button" class="row-action" aria-label={t('common.next')} disabled={offset + limit >= total} onclick={() => { offset += limit; void load(); }}>{t('common.next')}<ChevronRight size={18} /></button></div></footer>{/if}
</section>

<style>
  .grow { flex: 1; min-width: 14rem; }
  .align-end { align-self: flex-end; }
  .moves td { vertical-align: middle; }
  .reason { min-width: 10rem; max-width: 26rem; overflow-wrap: anywhere; }
  .small { min-height: calc(var(--control-height) - 6px); font-size: .9rem; }
  .text-success { color: var(--success); } .text-danger { color: var(--danger); }
</style>
