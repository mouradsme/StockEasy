<script lang="ts">
  import { locale, t } from '../i18n.svelte';
  import { fields, parseTemplate, render, sampleData, type DocumentKind, type PrintData } from '../print';

  let { value = $bindable(''), valid = $bindable(false), kind = 'invoice', language, data }: {
    value?: string;
    valid?: boolean;
    kind?: DocumentKind;
    language?: string;
    data?: PrintData;
  } = $props();
  const editorId = $props.id();
  const result = $derived.by(() => {
    const code = language ?? locale.code;
    try {
      const template = parseTemplate(value);
      return { html: render(template, data ?? sampleData(kind, code), code), error: false };
    } catch { return { html: '', error: true }; }
  });
  $effect(() => { valid = !result.error; });
</script>

<div class="template-layout">
  <div class="stack">
    <div class="field">
      <label for={editorId}>{t('templates.json')}</label>
      <textarea id={editorId} class="template-json" bind:value spellcheck="false" aria-invalid={result.error} aria-describedby={`${editorId}-status`}></textarea>
      <span id={`${editorId}-status`} class:field-error={result.error} class:success-text={!result.error} role="status">{t(result.error ? 'errors.invalidTemplate' : 'templates.valid')}</span>
    </div>
    <details>
      <summary>{t('templates.fields')}</summary>
      <ul>{#each fields as field}<li><code>{`{{${field}}}`}</code></li>{/each}</ul>
    </details>
  </div>
  <div class="field">
    <h3>{t('templates.preview')}{#if !data} · {t('templates.sample')}{/if}</h3>
    {#if !result.error}<iframe class="print-preview" title={t('templates.preview')} sandbox="" srcdoc={result.html}></iframe>{/if}
  </div>
</div>