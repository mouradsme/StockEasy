<script module lang="ts">
  import type { DocumentKind } from '../lib/print';
  export type TemplateKind = DocumentKind | 'zreport';
  export interface TemplateRow { id: number; name: string; kind: TemplateKind; language: string; isDefault: boolean; body: unknown }
  export const templateKinds: TemplateKind[] = ['ticket', 'delivery', 'invoice', 'credit', 'receipt', 'zreport'];
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { Save, X, RotateCcw, Printer } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t, translate, locale, languages } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { defaultTemplate, serializeTemplate, parseTemplate, sampleData, render, printHtml } from '../lib/print';
  import JsonEditor from '../lib/ui/TemplateEditor.svelte';
  let { id = router.params.id ? Number(router.params.id) : null, duplicate = false, initialKind = 'invoice', onsaved = () => navigate('templates'), onclose = () => navigate('templates') }:
    { id?: number | null; duplicate?: boolean; initialKind?: TemplateKind; onsaved?: () => void; onclose?: () => void } = $props();
  let name = $state('');
  let kind = $state<TemplateKind>('invoice');
  let language = $state('fr');
  let isDefault = $state(false);
  let value = $state('');
  let valid = $state(false);
  let company = $state<Record<string, string>>({});
  let loading = $state(true);
  let ready = $state(false);
  let pending = $state(false);
  let printing = $state(false);
  let saved = $state(false);
  let error = $state('');
  let alive = true;
  const preview = $derived.by(() => {
    const data = sampleData(kind === 'zreport' ? 'ticket' : kind, language);
    data.company = { ...data.company, ...company };
    if (kind === 'zreport') {
      data.document.kind = 'zreport'; data.customer = null;
      data.document.lines = data.document.lines.map(line => ({ ...line, name: translate(language, 'registers.sales'), sku: '' }));
    }
    return data;
  });
  function defaults() {
    const body = defaultTemplate(kind === 'zreport' ? 'ticket' : kind);
    if (kind === 'zreport') body.blocks = [{ type: 'company' }, { type: 'heading' }, { type: 'lines', columns: ['name', 'totalTtc'] }, { type: 'text', content: '{{document.note}}' }];
    return serializeTemplate(body);
  }
  async function load() {
    loading = true; error = '';
    try {
      const [rows, settings] = await Promise.all([execute<TemplateRow[]>('list_templates', { kind: null }), execute<Record<string, string>>('get_settings')]);
      if (!alive) return;
      company = settings;
      if (id !== null) {
        const row = rows.find(item => item.id === id);
        if (!row) throw { code: 'not_found', message: 'errors.notFound' };
        name = duplicate ? `${row.name} (${t('common.copy')})` : row.name;
        kind = row.kind; language = row.language; isDefault = !duplicate && row.isDefault;
        value = JSON.stringify(row.body, null, 2);
      } else { kind = initialKind; language = locale.code; isDefault = !rows.some(row => row.kind === kind); value = defaults(); }
      ready = true;
    } catch (cause) { if (alive) error = errorMessage(cause); } finally { if (alive) loading = false; }
  }
  onMount(() => { void load(); return () => { alive = false; }; });
  async function save(event: SubmitEvent) {
    event.preventDefault(); if (pending || printing || !ready || !valid || !can('templates.edit')) return;
    pending = true; error = ''; saved = false;
    try {
      const body = parseTemplate(value);
      await execute('save_template', { id: duplicate ? null : id, name, kind, language, isDefault, body });
      saved = true; onsaved();
    } catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
  async function testPrint() {
    if (printing || pending || !valid) return;
    printing = true; error = '';
    try { await printHtml(render(parseTemplate(value), preview, language)); }
    catch (cause) { error = errorMessage(cause); } finally { printing = false; }
  }
  function reset() { if (window.confirm(t('common.unsavedChanges'))) { value = defaults(); saved = false; } }
</script>

<section>
  <header class="page-header"><h2>{t(duplicate ? 'templates.duplicate' : id === null ? 'templates.new' : 'templates.edit')}</h2><button class="icon-button" title={t('common.close')} aria-label={t('common.close')} disabled={pending || printing} onclick={onclose}><X size={18} /></button></header>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if saved}<p class="alert success" role="status">{t('common.saved')}</p>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>{:else if !ready}<button onclick={() => void load()}>{t('common.retry')}</button>{:else}
    <form onsubmit={save}>
      <fieldset disabled={pending || printing || !can('templates.edit')}><div class="form-grid">
        <label class="field">{t('templates.name')}<input bind:value={name} required maxlength={200} /></label>
        <label class="field">{t('templates.kind')}<select bind:value={kind}>{#each templateKinds as item}<option value={item}>{t(item === 'zreport' ? 'registers.report' : `documents.${item}`)}</option>{/each}</select></label>
        <label class="field">{t('templates.language')}<select bind:value={language}>{#each languages as item}<option value={item.code}>{item.name}</option>{/each}</select></label>
        <label class="checkbox"><input type="checkbox" bind:checked={isDefault} />{t('templates.isDefault')}</label>
      </div></fieldset>
      <div class="toolbar">{#if can('templates.edit')}<button type="button" disabled={pending || printing} onclick={reset}><RotateCcw size={16} />{t('templates.reset')}</button>{/if}<button type="button" disabled={!valid || pending || printing} onclick={() => void testPrint()}><Printer size={16} />{t('templates.testPrint')}</button><span class="badge">{t('templates.sample')}</span></div>
      <fieldset disabled={pending || printing || !can('templates.edit')}><JsonEditor bind:value bind:valid kind={kind === 'zreport' ? 'ticket' : kind} {language} data={preview} /></fieldset>
      <footer class="dialog-footer"><button type="button" disabled={pending || printing} onclick={onclose}>{t('common.cancel')}</button>{#if can('templates.edit')}<button type="submit" disabled={!valid || pending || printing || saved}><Save size={16} />{t(pending ? 'common.saving' : 'common.save')}</button>{/if}</footer>
    </form>
  {/if}
</section>