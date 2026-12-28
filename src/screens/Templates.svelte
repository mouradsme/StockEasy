<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus, Pencil, Copy, Trash2, Star, RefreshCw, ChevronLeft, ChevronRight, Eye, FileText, Receipt } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t, languages } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import TemplateEditor, { templateKinds, type TemplateKind, type TemplateRow } from './TemplateEditor.svelte';
  import TemplatePresetPicker from './TemplatePresetPicker.svelte';
  import type { TemplatePreset } from '../lib/print';
  import { ensureTemplates } from '../lib/templateSeed';
  let rows = $state<TemplateRow[]>([]);
  let kind = $state<TemplateKind | null>(null);
  let language = $state('');
  let query = $state('');
  let page = $state(0);
  let loading = $state(true);
  let pending = $state(false);
  let editing = $state(false);
  let selected = $state<number | null>(null);
  let duplicate = $state(false);
  let picking = $state(false);
  let preset = $state.raw<TemplatePreset | null>(null);
  let newKind = $state<TemplateKind>('invoice');
  let error = $state('');
  let notice = $state('');
  let generation = 0;
  const filtered = $derived(rows.filter(row => templateKinds().includes(row.kind) && (!language || row.language === language) && row.name.toLocaleLowerCase().includes(query.toLocaleLowerCase())));
  function paperOf(row: TemplateRow) { const paper = row.body && typeof row.body === 'object' ? (row.body as { paper?: unknown }).paper : undefined; return paper === '80mm' || paper === 'A5' ? paper : 'A4'; }
  async function load() {
    const request = ++generation; loading = true; error = '';
    try {
      if (can('templates.edit')) await ensureTemplates().catch(() => 0);
      const result = await execute<TemplateRow[]>('list_templates', { kind }); if (request === generation) { rows = result; page = 0; } }
    catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });
  function edit(id: number | null, copy = false) { selected = id; duplicate = copy; preset = null; editing = true; notice = ''; }
  function create(choice: { preset: TemplatePreset | null; kind: TemplateKind }) { selected = null; duplicate = false; preset = choice.preset; newKind = choice.kind; editing = true; notice = ''; }
  async function remove(row: TemplateRow) {
    if (pending || !can('templates.edit') || !window.confirm(t('templates.deleteConfirm'))) return;
    pending = true; error = ''; notice = '';
    try { await execute('delete_template', { id: row.id }); notice = 'common.deleted'; await load(); }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
  async function makeDefault(row: TemplateRow) {
    if (pending || !can('templates.edit') || row.isDefault) return;
    pending = true; error = ''; notice = '';
    try { await execute('save_template', { ...row, isDefault: true }); notice = 'common.saved'; await load(); }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<div class="page">
  {#if !editing}<header class="page-header"><h1>{t('templates.title')}</h1>{#if can('templates.edit')}<button class="primary" disabled={pending} onclick={() => picking = true}><Plus size={18} />{t('templates.new')}</button>{/if}</header>{/if}
  {#if editing}{#key `${selected}-${duplicate}-${preset?.id}`}<TemplateEditor id={selected} {duplicate} {preset} initialKind={selected === null ? newKind : kind ?? 'invoice'} onclose={() => editing = false} onsaved={() => { editing = false; notice = 'common.saved'; void load(); }} />{/key}{:else}
    <div class="toolbar"><input class="search" aria-label={t('common.search')} placeholder={t('common.search')} bind:value={query} oninput={() => page = 0} /><select aria-label={t('templates.kind')} bind:value={kind} onchange={() => void load()}><option value={null}>{t('common.all')}</option>{#each templateKinds() as item}<option value={item}>{t(item === 'zreport' ? 'registers.report' : `documents.${item}`)}</option>{/each}</select><select aria-label={t('templates.language')} bind:value={language} onchange={() => page = 0}><option value="">{t('common.all')}</option>{#each languages as item}<option value={item.code}>{item.name}</option>{/each}</select><button class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading || pending} onclick={() => void load()}><RefreshCw size={18} /></button></div>
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if notice}<p class="alert success" role="status">{t(notice)}</p>{/if}
    {#if loading}<p role="status">{t('common.loading')}</p>{:else if !error}<div class="table-wrap"><table><thead><tr><th>{t('templates.name')}</th><th>{t('templates.kind')}</th><th>{t('templates.paper')}</th><th>{t('templates.language')}</th><th>{t('templates.isDefault')}</th><th>{t('common.actions')}</th></tr></thead><tbody>{#each filtered.slice(page * 25, (page + 1) * 25) as row (row.id)}<tr><td><button type="button" class="link-button" disabled={pending} onclick={() => edit(row.id)}>{row.name}</button></td><td>{t(row.kind === 'zreport' ? 'registers.report' : `documents.${row.kind}`)}</td><td><span class="badge">{#if paperOf(row) !== '80mm'}<FileText size={13} />{t(paperOf(row) === 'A5' ? 'templates.a5' : 'templates.a4')}{:else}<Receipt size={13} />{t('templates.receipt')}{/if}</span></td><td>{languages.find(item => item.code === row.language)?.name ?? row.language}</td><td>{#if row.isDefault}<span class="badge success"><Star size={14} />{t('templates.isDefault')}</span>{:else if can('templates.edit')}<button class="icon-button" title={t('templates.isDefault')} aria-label={`${t('templates.isDefault')} ${row.name}`} disabled={pending} onclick={() => void makeDefault(row)}><Star size={16} /></button>{/if}</td><td><div class="actions"><button class="icon-button" title={t(can('templates.edit') ? 'common.edit' : 'common.preview')} aria-label={`${t(can('templates.edit') ? 'common.edit' : 'common.preview')} ${row.name}`} disabled={pending} onclick={() => edit(row.id)}>{#if can('templates.edit')}<Pencil size={16} />{:else}<Eye size={16} />{/if}</button>{#if can('templates.edit')}<button class="row-action" title={t('templates.duplicate')} aria-label={`${t('templates.duplicate')} ${row.name}`} disabled={pending} onclick={() => edit(row.id, true)}><Copy size={16} />{t('templates.duplicate')}</button><button class="row-action danger-action danger" title={t('common.delete')} aria-label={`${t('common.delete')} ${row.name}`} disabled={pending} onclick={() => void remove(row)}><Trash2 size={16} />{t('common.delete')}</button>{/if}</div></td></tr>{:else}<tr><td colspan="6" class="empty-state">{t('templates.empty')}</td></tr>{/each}</tbody></table></div>
      <footer class="pagination"><span>{t('common.results', { count: filtered.length })}</span><div class="button-group"><button class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={page === 0 || pending} onclick={() => page--}><ChevronLeft size={18} />{t('common.previous')}</button><span>{t('common.pageOf', { page: page + 1, total: Math.max(1, Math.ceil(filtered.length / 25)) })}</span><button class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={(page + 1) * 25 >= filtered.length || pending} onclick={() => page++}>{t('common.next')}<ChevronRight size={18} /></button></div></footer>
    {/if}
  {/if}
</div>

<TemplatePresetPicker bind:open={picking} initialKind={kind} onpick={create} />

<style>
  .link-button:hover:not(:disabled) { background: none; color: var(--primary); text-decoration: underline; text-underline-offset: 3px; }
</style>
