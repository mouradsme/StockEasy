<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus, Pencil, Trash2, Save, RefreshCw, Check, ChevronLeft, ChevronRight } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import type { PriceLevel } from './ProductEditor.svelte';
  let rows = $state<PriceLevel[]>([]);
  let page = $state(0);
  let id = $state<number | null>(null);
  let name = $state('');
  let position = $state(0);
  let isDefault = $state(false);
  let editing = $state(false);
  let loading = $state(true);
  let pending = $state(false);
  let error = $state('');
  let notice = $state('');
  let generation = 0;
  async function load() {
    const request = ++generation; loading = true; error = '';
    try { const result = await execute<PriceLevel[]>('list_price_levels'); if (request === generation) { rows = result; page = Math.min(page, Math.max(0, Math.ceil(rows.length / 25) - 1)); } }
    catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });
  function edit(row?: PriceLevel) { id = row?.id ?? null; name = row?.name ?? ''; position = row?.position ?? rows.length; isDefault = row?.isDefault ?? rows.length === 0; editing = true; notice = ''; }
  async function save(event: SubmitEvent) {
    event.preventDefault(); if (pending || !can('prices.edit')) return;
    pending = true; error = '';
    try { await execute('save_price_level', { id, name, position, isDefault }); editing = false; notice = 'common.saved'; await load(); }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
  async function remove(row: PriceLevel) {
    if (pending || row.isDefault || !can('prices.edit') || !window.confirm(t('common.confirmDelete'))) return;
    pending = true; error = '';
    try { await execute('delete_price_level', { id: row.id }); notice = 'common.deleted'; await load(); }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<section class="section">
  <header class="page-header"><h2>{t('products.priceLevels')}</h2><div class="button-group"><button class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={pending || loading} onclick={() => void load()}><RefreshCw size={18} /></button>{#if can('prices.edit')}<button disabled={pending || loading} onclick={() => edit()}><Plus size={18} />{t('products.newPriceLevel')}</button>{/if}</div></header>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if notice}<p class="alert success" role="status">{t(notice)}</p>{/if}
  {#if editing && can('prices.edit')}<form onsubmit={save}><fieldset disabled={pending}><div class="form-grid"><label class="field">{t('common.name')}<input bind:value={name} required maxlength={100} /></label><label class="field">{t('products.position')}<input type="number" bind:value={position} min="0" max={Number.MAX_SAFE_INTEGER} step="1" required /></label><label class="checkbox"><input type="checkbox" bind:checked={isDefault} disabled={rows.some(row => row.id === id && row.isDefault)} />{t('products.isDefault')}</label></div><div class="dialog-footer"><button type="button" onclick={() => editing = false}>{t('common.cancel')}</button><button type="submit"><Save size={16} />{t(pending ? 'common.saving' : 'common.save')}</button></div></fieldset></form>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>{:else}<div class="table-wrap"><table><thead><tr><th>{t('products.position')}</th><th>{t('common.name')}</th><th>{t('products.isDefault')}</th><th>{t('common.actions')}</th></tr></thead><tbody>{#each rows.slice(page * 25, (page + 1) * 25) as row (row.id)}<tr><td>{row.position}</td><td>{row.name}</td><td>{#if row.isDefault}<span class="badge success"><Check size={14} />{t('products.isDefault')}</span>{/if}</td><td><div class="actions">{#if can('prices.edit')}<button class="row-action" title={t('common.edit')} aria-label={`${t('common.edit')} ${row.name}`} disabled={pending} onclick={() => edit(row)}><Pencil size={16} />{t('common.edit')}</button>{#if !row.isDefault}<button class="row-action danger-action danger" title={t('common.delete')} aria-label={`${t('common.delete')} ${row.name}`} disabled={pending} onclick={() => void remove(row)}><Trash2 size={16} />{t('common.delete')}</button>{/if}{/if}</div></td></tr>{:else}<tr><td colspan="4" class="empty-state">{t('common.empty')}</td></tr>{/each}</tbody></table></div>
    <footer class="pagination"><span>{t('common.results', { count: rows.length })}</span><div class="button-group"><button class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={page === 0 || pending} onclick={() => page--}><ChevronLeft size={18} />{t('common.previous')}</button><span>{t('common.pageOf', { page: page + 1, total: Math.max(1, Math.ceil(rows.length / 25)) })}</span><button class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={(page + 1) * 25 >= rows.length || pending} onclick={() => page++}>{t('common.next')}<ChevronRight size={18} /></button></div></footer>
  {/if}
</section>