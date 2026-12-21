<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus, Pencil, Trash2, Save, RefreshCw, ChevronLeft, ChevronRight } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import type { Brand } from '../lib/catalog/catalog';
  let rows = $state<Brand[]>([]);
  let id = $state<number | null>(null);
  let name = $state('');
  let editing = $state(false);
  let loading = $state(true);
  let pending = $state(false);
  let error = $state('');
  let notice = $state('');
  let query = $state('');
  let page = $state(0);
  let generation = 0;
  const filtered = $derived(rows.filter(row => row.name.toLocaleLowerCase().includes(query.toLocaleLowerCase())));
  async function load() {
    const request = ++generation; loading = true; error = '';
    try { const result = await execute<Brand[]>('list_brands'); if (request === generation) { rows = result; page = Math.min(page, Math.max(0, Math.ceil(filtered.length / 25) - 1)); } }
    catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });
  function edit(row?: Brand) { id = row?.id ?? null; name = row?.name ?? ''; editing = true; notice = ''; }
  async function save(event: SubmitEvent) {
    event.preventDefault(); if (pending || !can('products.edit')) return;
    pending = true; error = '';
    try { await execute('save_brand', { id, name }); editing = false; notice = 'common.saved'; await load(); }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
  async function remove(row: Brand) {
    if (pending || !can('products.edit') || !window.confirm(t('common.confirmDelete'))) return;
    pending = true; error = '';
    try { await execute('delete_brand', { id: row.id }); notice = 'common.deleted'; await load(); }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<section class="section">
  <header class="page-header"><h2>{t('products.brands')}</h2>{#if can('products.edit')}<button disabled={pending} onclick={() => edit()}><Plus size={18} />{t('products.newBrand')}</button>{/if}</header>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if notice}<p class="alert success" role="status">{t(notice)}</p>{/if}
  {#if editing && can('products.edit')}<form onsubmit={save}><fieldset disabled={pending}><div class="toolbar"><label class="field search">{t('common.name')}<input bind:value={name} maxlength={100} required /></label><button type="submit"><Save size={16} />{t(pending ? 'common.saving' : 'common.save')}</button><button type="button" onclick={() => editing = false}>{t('common.cancel')}</button></div></fieldset></form>{/if}
  <div class="toolbar"><input class="search" aria-label={t('common.search')} placeholder={t('common.search')} bind:value={query} oninput={() => page = 0} /><button class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading || pending} onclick={() => void load()}><RefreshCw size={18} /></button></div>
  {#if loading}<p role="status">{t('common.loading')}</p>{:else}
    <div class="table-wrap"><table><thead><tr><th>{t('common.name')}</th><th class="numeric">{t('products.title')}</th><th>{t('common.actions')}</th></tr></thead><tbody>{#each filtered.slice(page * 25, (page + 1) * 25) as row (row.id)}<tr><td>{row.name}</td><td class="numeric">{row.products ?? 0}</td><td><div class="actions">{#if can('products.edit')}<button class="row-action" title={t('common.edit')} aria-label={`${t('common.edit')} ${row.name}`} disabled={pending} onclick={() => edit(row)}><Pencil size={16} />{t('common.edit')}</button><button class="row-action danger-action danger" title={t('common.delete')} aria-label={`${t('common.delete')} ${row.name}`} disabled={pending} onclick={() => void remove(row)}><Trash2 size={16} />{t('common.delete')}</button>{/if}</div></td></tr>{:else}<tr><td colspan="3" class="empty-state">{t('common.empty')}</td></tr>{/each}</tbody></table></div>
    <footer class="pagination"><span>{t('common.results', { count: filtered.length })}</span><div class="button-group"><button class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={page === 0 || pending} onclick={() => page--}><ChevronLeft size={18} />{t('common.previous')}</button><span>{t('common.pageOf', { page: page + 1, total: Math.max(1, Math.ceil(filtered.length / 25)) })}</span><button class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={(page + 1) * 25 >= filtered.length || pending} onclick={() => page++}>{t('common.next')}<ChevronRight size={18} /></button></div></footer>
  {/if}
</section>