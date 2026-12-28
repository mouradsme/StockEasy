<script module lang="ts">
  import { can, session } from '../lib/session.svelte';
  import type { DocumentKind } from '../lib/print';
  export type TemplateKind = DocumentKind | 'zreport';
  export interface TemplateRow { id: number; name: string; kind: TemplateKind; language: string; isDefault: boolean; body: unknown }
  const allKinds: TemplateKind[] = ['ticket', 'delivery', 'invoice', 'credit', 'receipt', 'zreport'];
  /** The end-of-day report belongs to the cash registers, so the no-registers build leaves it out. */
  export const templateKinds = (): TemplateKind[] => allKinds.filter(kind => kind !== 'zreport' || !session.noRegisters);
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { Save, ArrowLeft, RotateCcw, Printer } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t, translate, locale, languages } from '../lib/i18n.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { defaultTemplate, serializeTemplate, parseTemplate, sampleData, render, presetTemplate, type TemplatePreset } from '../lib/print';
  import { printPage } from '../lib/printPreview.svelte';
  import TemplateBuilder from '../lib/ui/TemplateBuilder.svelte';
  let { id = router.params.id ? Number(router.params.id) : null, duplicate = false, initialKind = 'invoice', preset = null, onsaved = () => navigate('templates'), onclose = () => navigate('templates') }:
    { id?: number | null; duplicate?: boolean; initialKind?: TemplateKind; preset?: TemplatePreset | null; onsaved?: () => void; onclose?: () => void } = $props();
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
    data.company = { ...data.company, ...Object.fromEntries(Object.entries(company).filter(([, item]) => item !== '')) };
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
      } else {
        kind = preset?.kind ?? initialKind; language = locale.code; isDefault = !rows.some(row => row.kind === kind);
        if (preset) { name = t(`templates.presets.${preset.id}.name`); value = serializeTemplate(presetTemplate(preset.id) ?? defaultTemplate()); } else value = defaults();
      }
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
    try { await printPage(render(parseTemplate(value), preview, language)); }
    catch (cause) { error = errorMessage(cause); } finally { printing = false; }
  }
  function reset() { if (window.confirm(t('common.unsavedChanges'))) { value = defaults(); saved = false; } }
</script>

<section class="template-editor">
  <form onsubmit={save}>
    <header class="editor-head">
      <button type="button" class="icon-button ghost" title={t('common.back')} aria-label={t('common.back')} disabled={pending || printing} onclick={onclose}><ArrowLeft size={19} /></button>
      <div class="editor-title"><h2>{t(duplicate ? 'templates.duplicate' : id === null ? 'templates.new' : 'templates.edit')}</h2></div>
      <span class="spacer"></span>
      {#if ready}
        {#if can('templates.edit')}<button type="button" class="ghost" disabled={pending || printing} onclick={reset}><RotateCcw size={16} />{t('templates.reset')}</button>{/if}
        <button type="button" disabled={!valid || pending || printing} onclick={() => void testPrint()}><Printer size={16} />{t('templates.testPrint')}</button>
        <button type="button" disabled={pending || printing} onclick={onclose}>{t('common.cancel')}</button>
        {#if can('templates.edit')}<button type="submit" disabled={!valid || pending || printing || saved}><Save size={16} />{t(pending ? 'common.saving' : 'common.save')}</button>{/if}
      {/if}
    </header>
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if saved}<p class="alert success" role="status">{t('common.saved')}</p>{/if}
    {#if loading}<p role="status" class="muted">{t('common.loading')}</p>{:else if !ready}<button type="button" onclick={() => void load()}>{t('common.retry')}</button>{:else}
      <fieldset class="meta" disabled={pending || printing || !can('templates.edit')}>
        <label class="field name">{t('templates.name')}<input bind:value={name} required maxlength={200} /></label>
        <label class="field">{t('templates.kind')}<select bind:value={kind}>{#each templateKinds() as item}<option value={item}>{t(item === 'zreport' ? 'registers.report' : `documents.${item}`)}</option>{/each}</select></label>
        <label class="field">{t('templates.language')}<select bind:value={language}>{#each languages as item}<option value={item.code}>{item.name}</option>{/each}</select></label>
        <label class="checkbox default-toggle"><input type="checkbox" bind:checked={isDefault} />{t('templates.isDefault')}</label>
        <span class="badge sample">{t('templates.sample')}</span>
      </fieldset>
      <TemplateBuilder bind:value bind:valid kind={kind === 'zreport' ? 'ticket' : kind} {language} data={preview} readonly={pending || printing || !can('templates.edit')} />
    {/if}
  </form>
</section>

<style>
  .template-editor form { display: flex; flex-direction: column; gap: 1rem; }
  .editor-head { display: flex; align-items: center; gap: .6rem; flex-wrap: wrap; }
  .editor-title { display: grid; line-height: 1.2; }
  .meta { display: flex; align-items: end; gap: .75rem 1rem; flex-wrap: wrap; border: 0; padding: 0; }
  .meta .field { min-width: 170px; }
  .meta .name { flex: 1; min-width: 220px; }
  .default-toggle { white-space: nowrap; }
  .sample { margin-inline-start: auto; align-self: center; }
</style>
