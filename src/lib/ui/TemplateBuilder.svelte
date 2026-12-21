<script lang="ts">
  import { tick, untrack } from 'svelte';
  import {
    Building2, Heading1, UserRound, Table2, Calculator, Type, PanelBottom, Wallet, GripVertical, ChevronUp, ChevronDown, Copy, Trash2, Plus,
    ZoomIn, ZoomOut, Maximize2, Braces, PencilRuler, FileText, Receipt, AlignLeft, AlignCenter, AlignRight, CircleAlert, X
  } from 'lucide-svelte';
  import { locale, t } from '../i18n.svelte';
  import { companyFields, customerFields, lineColumns, totalFields, render, sampleData, validateTemplate } from '../print';
  import { isAllowedField } from '../print/fields';
  import type { Alignment, Block, DocumentKind, LineColumn, PrintData, Template } from '../print';

  let { value = $bindable(''), valid = $bindable(false), kind = 'invoice', language, data, readonly = false }: {
    value?: string;
    valid?: boolean;
    kind?: DocumentKind;
    language?: string;
    data?: PrintData;
    readonly?: boolean;
  } = $props();

  type BlockType = Block['type'];
  type Mode = 'design' | 'json';
  const id = $props.id();
  const blockTypes: BlockType[] = ['company', 'heading', 'customer', 'party', 'balance', 'lines', 'totals', 'summary', 'text', 'footer'];
  const icons = { company: Building2, heading: Heading1, customer: UserRound, party: UserRound, balance: Wallet, lines: Table2, totals: Calculator, summary: Calculator, text: Type, footer: PanelBottom };
  const alignable: BlockType[] = ['company', 'heading', 'text', 'footer'];
  const columnLabels: Record<LineColumn, string> = { sku: 'sku', name: 'label', qty: 'qty', unit: 'unit', unitPrice: 'unitPrice', discount: 'discount', taxRate: 'taxRate', totalHt: 'ht', totalTax: 'tax', totalTtc: 'ttc' };
  const defaultColumns: LineColumn[] = ['name', 'qty', 'unitPrice', 'totalTtc'];
  const documentFields = ['number', 'date', 'kind', 'status', 'note', 'totalHt', 'totalTax', 'totalTtc', 'paid', 'due', 'amountInWords', 'currency'];
  const fallback: Template = { version: 1, paper: 'A4', margins: { top: 12, right: 12, bottom: 12, left: 12 }, blocks: [{ type: 'heading' }] };
  const mm = 96 / 25.4;
  const alignments = [{ option: 'left', icon: AlignLeft }, { option: 'center', icon: AlignCenter }, { option: 'right', icon: AlignRight }] as const;
  const sides = ['top', 'right', 'bottom', 'left'] as const;

  function tryParse(text: string): Template | null {
    try { return validateTemplate(JSON.parse(text)); } catch { return null; }
  }

  const initial = untrack(() => tryParse(value));
  let template = $state<Template>(initial ?? structuredClone(fallback));
  let mode = $state<Mode>(initial ? 'design' : 'json');
  let jsonText = $state(untrack(() => value));
  let jsonError = $state(!initial);
  let lastEmitted = untrack(() => value);
  let selected = $state<number | null>(null);
  let panel = $state<'block' | 'page'>('page');
  let adding = $state(false);
  let dragFrom = $state<number | null>(null);
  let dropAt = $state<number | null>(null);
  let zoom = $state<number | null>(null);
  let stageWidth = $state(0);
  let paperHeight = $state(297 * mm);
  let frame = $state<HTMLIFrameElement>();
  let frameReady = $state(false);
  let contentInput = $state<HTMLTextAreaElement | HTMLInputElement>();
  let fieldWarning = $state(false);

  // Builder edits flow out as pretty JSON; JSON-mode edits flow in only when they parse.
  $effect(() => {
    const text = JSON.stringify(template, null, 2);
    if (mode !== 'design') return;
    untrack(() => { if (text !== lastEmitted) { lastEmitted = text; value = text; jsonText = text; } });
  });
  $effect(() => {
    const next = value;
    untrack(() => {
      if (next === lastEmitted) return;
      lastEmitted = next; jsonText = next;
      const parsed = tryParse(next);
      jsonError = !parsed;
      if (parsed) { template = parsed; selected = null; panel = 'page'; } else mode = 'json';
    });
  });

  const current = $derived(selected !== null ? template.blocks[selected] ?? null : null);
  const paperWidth = $derived((template.paper === '80mm' ? 80 : 210) * mm);
  const marginLimit = $derived(template.paper === '80mm' ? 60 : 190);
  const marginsInvalid = $derived(Object.values(template.margins).some(side => !Number.isSafeInteger(side) || side < 0 || side > 40));
  const marginSumInvalid = $derived(template.margins.left + template.margins.right >= marginLimit);
  const fitScale = $derived(stageWidth ? Math.min(1.15, Math.max(.3, (stageWidth - 56) / paperWidth)) : 1);
  const scale = $derived(zoom ?? fitScale);
  const preview = $derived.by(() => {
    const code = language ?? locale.code;
    try {
      return render($state.snapshot(template) as Template, data ?? sampleData(kind, code), code, { annotate: true, emptyLabels: emptyLabels() });
    } catch { return null; }
  });
  $effect(() => { valid = preview !== null && (mode === 'design' || !jsonError); });

  function emptyLabels() {
    return Object.fromEntries(blockTypes.map(type => [type, type === 'customer' ? t('templates.emptyCustomer') : t(`templates.${type}`)]));
  }
  function textInvalid(text: string | undefined): boolean {
    if (text === undefined) return false;
    if ([...text.matchAll(/\{\{([^{}]+)\}\}/g)].some(match => !isAllowedField(match[1].trim()))) return true;
    const rest = text.replace(/\{\{[^{}]+\}\}/g, '');
    return rest.includes('{{') || rest.includes('}}');
  }
  function blockInvalid(block: Block): boolean {
    if (block.type === 'text' || block.type === 'footer') return textInvalid(block.content);
    if (block.type === 'heading') return textInvalid(block.text);
    return false;
  }

  /* ---------- Preview frame ---------- */
  function measure() {
    const doc = frame?.contentDocument;
    if (!doc?.body) return;
    const style = getComputedStyle(doc.body);
    const height = doc.body.offsetTop + doc.body.offsetHeight + parseFloat(style.marginBottom || '0');
    const minimum = (template.paper === 'A4' ? 297 : template.paper === 'A5' ? 148 : 90) * mm;
    paperHeight = Math.max(minimum, Math.ceil(height));
  }
  function markSelection() {
    const doc = frame?.contentDocument;
    if (!doc) return;
    for (const element of doc.querySelectorAll('[data-selected]')) element.removeAttribute('data-selected');
    if (selected === null) return;
    const element = doc.querySelector(`[data-block="${selected}"]`);
    element?.setAttribute('data-selected', '');
  }
  function sync() {
    const doc = frame?.contentDocument;
    if (!doc || !preview) return;
    const next = new DOMParser().parseFromString(preview, 'text/html');
    doc.documentElement.lang = next.documentElement.lang;
    doc.documentElement.dir = next.documentElement.dir;
    let style = doc.head.querySelector('style');
    if (!style) { style = doc.createElement('style'); doc.head.append(style); }
    style.textContent = next.head.querySelector('style')?.textContent ?? '';
    doc.body.innerHTML = next.body.innerHTML;
    markSelection();
    measure();
  }
  function frameLoaded() {
    const doc = frame?.contentDocument;
    if (!doc) return;
    doc.addEventListener('click', event => {
      const target = (event.target as Element | null)?.closest?.('[data-block]');
      if (target) select(Number(target.getAttribute('data-block')));
    });
    frameReady = true;
    sync();
  }
  $effect(() => { preview; if (frameReady) untrack(sync); });
  $effect(() => { selected; if (frameReady) untrack(markSelection); });

  /* ---------- Block operations ---------- */
  function select(index: number | null) {
    selected = index; fieldWarning = false;
    if (index !== null) { panel = 'block'; adding = false; }
  }
  function newBlock(type: BlockType): Block {
    switch (type) {
      case 'company': return { type, fields: ['name', 'address', 'phone'], align: template.paper === '80mm' ? 'center' : 'left' };
      case 'heading': return { type };
      case 'customer': return { type, fields: ['name', 'address', 'phone'] };
      case 'lines': return { type, columns: template.paper === '80mm' ? ['name', 'qty', 'totalTtc'] : ['sku', 'name', 'qty', 'unitPrice', 'totalTtc'] };
      case 'party': case 'balance': case 'summary': return { type };
      case 'totals': return { type, fields: ['totalHt', 'totalTax', 'totalTtc'] };
      case 'text': return { type, content: '{{document.note}}' };
      case 'footer': return { type, align: 'center' };
    }
  }
  function add(type: BlockType) {
    if (readonly || template.blocks.length >= 64) return;
    const at = selected === null ? template.blocks.length : selected + 1;
    template.blocks.splice(at, 0, newBlock(type));
    select(at);
  }
  function move(from: number, to: number) {
    if (readonly || to < 0 || to >= template.blocks.length || from === to) return;
    const [block] = template.blocks.splice(from, 1);
    template.blocks.splice(to, 0, block);
    if (selected === from) selected = to;
    else if (selected !== null && from < selected && to >= selected) selected--;
    else if (selected !== null && from > selected && to <= selected) selected++;
  }
  function duplicate(index: number) {
    if (readonly || template.blocks.length >= 64) return;
    template.blocks.splice(index + 1, 0, structuredClone($state.snapshot(template.blocks[index])) as Block);
    select(index + 1);
  }
  function remove(index: number) {
    if (readonly || template.blocks.length <= 1) return;
    template.blocks.splice(index, 1);
    if (selected === index) { selected = null; panel = 'page'; }
    else if (selected !== null && selected > index) selected--;
  }
  function patch(changes: Record<string, unknown>) {
    if (readonly || selected === null) return;
    const block = template.blocks[selected] as Record<string, unknown>;
    for (const [key, item] of Object.entries(changes)) {
      if (item === undefined) delete block[key];
      else block[key] = item;
    }
  }
  function outlineKey(event: KeyboardEvent, index: number) {
    if (event.altKey && event.key === 'ArrowUp') { event.preventDefault(); move(index, index - 1); }
    else if (event.altKey && event.key === 'ArrowDown') { event.preventDefault(); move(index, index + 1); }
    else if (event.key === 'Delete') { event.preventDefault(); remove(index); }
  }

  /* ---------- Drag and drop ---------- */
  function dragStart(event: DragEvent, index: number) {
    if (readonly) { event.preventDefault(); return; }
    dragFrom = index;
    event.dataTransfer?.setData('text/plain', String(index));
    if (event.dataTransfer) event.dataTransfer.effectAllowed = 'move';
  }
  function dragOver(event: DragEvent, index: number) {
    if (dragFrom === null) return;
    event.preventDefault();
    const box = (event.currentTarget as HTMLElement).getBoundingClientRect();
    dropAt = event.clientY > box.top + box.height / 2 ? index + 1 : index;
  }
  function drop(event: DragEvent) {
    event.preventDefault();
    if (dragFrom !== null && dropAt !== null) move(dragFrom, dropAt > dragFrom ? dropAt - 1 : dropAt);
    dragEnd();
  }
  function dragEnd() { dragFrom = null; dropAt = null; }

  /* ---------- Field pickers ---------- */
  function fieldLabel(section: string, name: string): string {
    if (section === 'document') {
      if (name === 'kind') return t('templates.kind');
      if (name === 'status') return t('common.status');
      if (name === 'note') return t('print.notes');
      return t(`print.${name}`);
    }
    return name === 'code' ? t('common.code') : t(`print.${name}`);
  }
  function choiceLabel(block: Block, item: string): string {
    if (block.type === 'lines') return t(`print.${columnLabels[item as LineColumn]}`);
    return fieldLabel(block.type, item);
  }
  function choices(block: Block): { all: readonly string[]; current: string[]; key: 'fields' | 'columns' } | null {
    switch (block.type) {
      case 'company': return { all: companyFields, current: block.fields ?? [...companyFields], key: 'fields' };
      case 'customer': return { all: customerFields, current: block.fields ?? [...customerFields], key: 'fields' };
      case 'lines': return { all: lineColumns, current: block.columns ?? defaultColumns, key: 'columns' };
      case 'totals': return { all: totalFields, current: block.fields ?? [...totalFields], key: 'fields' };
      default: return null;
    }
  }
  function toggleChoice(key: string, current: string[], item: string) {
    if (current.includes(item)) {
      if (current.length === 1) { fieldWarning = true; return; }
      patch({ [key]: current.filter(entry => entry !== item) });
    } else patch({ [key]: [...current, item] });
    fieldWarning = false;
  }
  function moveChoice(key: string, current: string[], index: number, offset: number) {
    const next = [...current];
    const target = index + offset;
    if (target < 0 || target >= next.length) return;
    [next[index], next[target]] = [next[target], next[index]];
    patch({ [key]: next });
  }
  function summary(block: Block): string {
    switch (block.type) {
      case 'company': case 'customer': case 'totals': return t('templates.fieldsCount', { count: choices(block)?.current.length ?? 0 });
      case 'lines': return (block.columns ?? defaultColumns).map(column => t(`print.${columnLabels[column]}`)).join(' · ');
      case 'heading': return block.text ?? t('templates.kind');
      case 'text': return block.content || '—';
      case 'footer': return block.content ?? t('print.thankYou');
      case 'party': return `${t('print.customer')} · ${t('print.date')}`;
      case 'balance': return `${t('print.balance')} · ${t('print.number')}`;
      case 'summary': return `${t('print.itemCount')} · ${t('print.netToPay')}`;
    }
  }

  async function insertField(field: string, key: 'content' | 'text') {
    if (!field || selected === null || !current) return;
    const existing = String((current as Record<string, unknown>)[key] ?? '');
    const token = `{{${field}}}`;
    const start = contentInput?.selectionStart ?? existing.length;
    const end = contentInput?.selectionEnd ?? existing.length;
    patch({ [key]: existing.slice(0, start) + token + existing.slice(end) });
    await tick();
    contentInput?.focus();
    contentInput?.setSelectionRange(start + token.length, start + token.length);
  }

  /* ---------- Page ---------- */
  function setPaper(paper: Template['paper']) {
    if (readonly || template.paper === paper) return;
    template.paper = paper;
    template.margins = paper === 'A4' ? { top: 12, right: 12, bottom: 12, left: 12 } : paper === 'A5' ? { top: 8, right: 10, bottom: 8, left: 10 } : { top: 4, right: 4, bottom: 4, left: 4 };
    zoom = null;
  }
  function setMargin(side: keyof Template['margins'], raw: string) {
    if (readonly) return;
    const number = Number(raw);
    template.margins[side] = raw === '' || !Number.isFinite(number) ? 0 : Math.trunc(number);
  }

  /* ---------- JSON mode ---------- */
  function jsonInput(text: string) {
    jsonText = text; lastEmitted = text; value = text;
    const parsed = tryParse(text);
    jsonError = !parsed;
    if (parsed) { template = parsed; if (selected !== null && selected >= parsed.blocks.length) selected = null; }
  }
  function switchMode(next: Mode) {
    if (next === mode || (next === 'design' && jsonError)) return;
    mode = next;
    if (next === 'json') jsonText = JSON.stringify(template, null, 2);
  }
  function setZoom(next: number) { zoom = Math.min(2, Math.max(.3, Math.round(next * 10) / 10)); }
</script>

{#snippet alignControl(alignment: Alignment | undefined)}
  <div class="field">
    <span class="field-label" id={`${id}-align`}>{t('templates.alignment')}</span>
    <div class="segmented" role="group" aria-labelledby={`${id}-align`}>
      {#each alignments as { option, icon: Icon }}
        <button type="button" aria-pressed={(alignment ?? 'left') === option} onclick={() => patch({ align: option })}><Icon size={16} />{t(`templates.${option}`)}</button>
      {/each}
    </div>
  </div>
{/snippet}

{#snippet insertMenu(key: 'content' | 'text')}
  <select class="insert-field" aria-label={t('templates.insertField')} onchange={event => { const field = event.currentTarget.value; event.currentTarget.value = ''; void insertField(field, key); }}>
    <option value="">{t('templates.insertField')}…</option>
    <optgroup label={t('templates.company')}>{#each companyFields as field}<option value={`company.${field}`}>{fieldLabel('company', field)}</option>{/each}</optgroup>
    <optgroup label={t('templates.customer')}>{#each customerFields as field}<option value={`customer.${field}`}>{fieldLabel('customer', field)}</option>{/each}</optgroup>
    <optgroup label={t('templates.document')}>{#each documentFields as field}<option value={`document.${field}`}>{fieldLabel('document', field)}</option>{/each}</optgroup>
  </select>
{/snippet}

<div class="builder" class:json-mode={mode === 'json'}>
  <div class="builder-bar">
    <div class="segmented" role="group" aria-label={t('templates.blocks')}>
      <button type="button" aria-pressed={mode === 'design'} disabled={mode === 'json' && jsonError} onclick={() => switchMode('design')}><PencilRuler size={16} />{t('templates.design')}</button>
      <button type="button" aria-pressed={mode === 'json'} onclick={() => switchMode('json')}><Braces size={16} />JSON</button>
    </div>
    <span class="status" class:ok={valid} role="status">{#if valid}{t('templates.valid')}{:else}<CircleAlert size={15} />{t('errors.invalidTemplate')}{/if}</span>
    <span class="spacer"></span>
    <div class="zoom" role="group" aria-label={t('templates.preview')}>
      <button type="button" class="icon-button ghost" title={t('templates.zoomOut')} aria-label={t('templates.zoomOut')} onclick={() => setZoom(scale - .1)}><ZoomOut size={17} /></button>
      <span class="zoom-value">{Math.round(scale * 100)}%</span>
      <button type="button" class="icon-button ghost" title={t('templates.zoomIn')} aria-label={t('templates.zoomIn')} onclick={() => setZoom(scale + .1)}><ZoomIn size={17} /></button>
      <button type="button" class="icon-button ghost" title={t('templates.zoomFit')} aria-label={t('templates.zoomFit')} aria-pressed={zoom === null} onclick={() => zoom = null}><Maximize2 size={16} /></button>
    </div>
  </div>

  {#if mode === 'design'}
    <aside class="pane outline-pane" aria-label={t('templates.outline')}>
      <header class="pane-header"><h3>{t('templates.outline')}</h3><span class="muted">{template.blocks.length}</span></header>
      <button type="button" class="page-row" aria-pressed={selected === null} onclick={() => { select(null); panel = 'page'; }}>
        {#if template.paper === '80mm'}<Receipt size={17} />{:else}<FileText size={17} />{/if}
        <span><strong>{t('templates.page')}</strong><small>{t(template.paper === 'A4' ? 'templates.a4' : template.paper === 'A5' ? 'templates.a5' : 'templates.receipt')} · {template.margins.top}/{template.margins.right}/{template.margins.bottom}/{template.margins.left} mm</small></span>
      </button>
      <ol class="outline" ondragleave={event => { if (!(event.currentTarget as HTMLElement).contains(event.relatedTarget as Node)) dropAt = null; }}>
        {#each template.blocks as block, index}
          {@const Icon = icons[block.type]}
          <li class:selected={selected === index} class:dragging={dragFrom === index} class:drop-before={dropAt === index && dragFrom !== null} class:drop-after={dropAt === index + 1 && index === template.blocks.length - 1 && dragFrom !== null}
            draggable={!readonly} ondragstart={event => dragStart(event, index)} ondragover={event => dragOver(event, index)} ondrop={drop} ondragend={dragEnd}>
            <button type="button" class="outline-item" aria-pressed={selected === index} onclick={() => select(index)} onkeydown={event => outlineKey(event, index)}>
              {#if !readonly}<span class="grip" title={t('templates.dragHint')} aria-hidden="true"><GripVertical size={15} /></span>{/if}
              <span class="block-icon" aria-hidden="true"><Icon size={16} /></span>
              <span class="outline-text"><strong>{t(`templates.${block.type}`)}</strong><small class="truncate">{summary(block)}</small></span>
              {#if blockInvalid(block)}<CircleAlert size={16} class="danger-text" aria-label={t('errors.invalidTemplate')} />{/if}
            </button>
            {#if !readonly}
              <div class="outline-actions">
                <button type="button" class="icon-button ghost" title={t('templates.moveUp')} aria-label={`${t('templates.moveUp')} ${t(`templates.${block.type}`)}`} disabled={index === 0} onclick={() => move(index, index - 1)}><ChevronUp size={15} /></button>
                <button type="button" class="icon-button ghost" title={t('templates.moveDown')} aria-label={`${t('templates.moveDown')} ${t(`templates.${block.type}`)}`} disabled={index === template.blocks.length - 1} onclick={() => move(index, index + 1)}><ChevronDown size={15} /></button>
              </div>
            {/if}
          </li>
        {/each}
      </ol>
      {#if !readonly}
        <div class="add-area">
          <button type="button" class="add-toggle" aria-expanded={adding} disabled={template.blocks.length >= 64} onclick={() => adding = !adding}>{#if adding}<X size={16} />{:else}<Plus size={16} />{/if}{t('templates.addBlock')}</button>
          {#if adding}
            <div class="palette">
              {#each blockTypes as type}
                {@const Icon = icons[type]}
                <button type="button" onclick={() => add(type)}><Icon size={18} /><span>{t(`templates.${type}`)}</span></button>
              {/each}
            </div>
          {/if}
        </div>
      {/if}
    </aside>
  {:else}
    <section class="pane json-pane">
      <label class="field grow">
        <span class="field-label">{t('templates.json')}</span>
        <textarea id={`${id}-json`} class="template-json" value={jsonText} oninput={event => jsonInput(event.currentTarget.value)} readonly={readonly} spellcheck="false" aria-invalid={jsonError} aria-describedby={`${id}-json-status`}></textarea>
      </label>
      <span id={`${id}-json-status`} class:field-error={jsonError} class:success-text={!jsonError} role="status">{t(jsonError ? 'errors.invalidTemplate' : 'templates.valid')}</span>
      <details><summary>{t('templates.fields')}</summary><ul class="field-list">{#each [...companyFields.map(field => `company.${field}`), ...customerFields.map(field => `customer.${field}`), ...documentFields.map(field => `document.${field}`)] as field}<li><code>{`{{${field}}}`}</code></li>{/each}</ul></details>
    </section>
  {/if}

  <div class="stage" bind:clientWidth={stageWidth}>
    <div class="sheet-wrap" style:width={`${paperWidth * scale}px`} style:height={`${paperHeight * scale}px`} dir="ltr">
      <div class="sheet" class:receipt={template.paper === '80mm'} style:width={`${paperWidth}px`} style:height={`${paperHeight}px`} style:transform={`scale(${scale})`}>
        <iframe bind:this={frame} title={t('templates.preview')} sandbox="allow-same-origin" srcdoc={untrack(() => preview) ?? '<!doctype html><html><head><style></style></head><body></body></html>'} onload={frameLoaded} tabindex="-1"></iframe>
      </div>
    </div>
    {#if !preview}<p class="alert error stage-error" role="alert"><CircleAlert size={18} />{t('errors.invalidTemplate')}</p>{/if}
  </div>

  {#if mode === 'design'}
    <aside class="pane inspector" aria-label={t(panel === 'block' ? 'templates.block' : 'templates.page')}>
      <div class="segmented inspector-tabs" role="group">
        <button type="button" aria-pressed={panel === 'block'} onclick={() => panel = 'block'}>{t('templates.block')}</button>
        <button type="button" aria-pressed={panel === 'page'} onclick={() => panel = 'page'}>{t('templates.page')}</button>
      </div>
      <fieldset class="inspector-body" disabled={readonly}>
        {#if panel === 'page'}
          <div class="field">
            <span class="field-label" id={`${id}-paper`}>{t('templates.paper')}</span>
            <div class="paper-choice" role="group" aria-labelledby={`${id}-paper`}>
              <button type="button" aria-pressed={template.paper === 'A4'} onclick={() => setPaper('A4')}><FileText size={22} /><span>{t('templates.a4')}</span><small>210 × 297 mm</small></button>
              <button type="button" aria-pressed={template.paper === 'A5'} onclick={() => setPaper('A5')}><FileText size={22} /><span>{t('templates.a5')}</span><small>210 × 148 mm</small></button>
              <button type="button" aria-pressed={template.paper === '80mm'} onclick={() => setPaper('80mm')}><Receipt size={22} /><span>{t('templates.receipt')}</span><small>80 mm</small></button>
            </div>
          </div>
          <div class="field">
            <span class="field-label">{t('templates.margins')}</span>
            <div class="margins">
              {#each sides as side}
                <label class="margin-input"><span>{t(`templates.${side}`)}</span><input type="number" min="0" max="40" step="1" inputmode="numeric" value={template.margins[side]} aria-invalid={marginsInvalid || ((side === 'left' || side === 'right') && marginSumInvalid)} oninput={event => setMargin(side, event.currentTarget.value)} /></label>
              {/each}
            </div>
            {#if marginSumInvalid}<span class="field-error" role="alert">{t('templates.invalidMargins', { max: marginLimit })}</span>{:else}<span class="field-help">{t('templates.marginsHint')}</span>{/if}
          </div>
        {:else if !current}
          <div class="inspector-empty"><PencilRuler size={28} /><p>{t('templates.selectHint')}</p></div>
        {:else}
          {@const Icon = icons[current.type]}
          {@const options = choices(current)}
          <header class="inspector-head">
            <span class="block-icon" aria-hidden="true"><Icon size={17} /></span>
            <h3>{t(`templates.${current.type}`)}</h3>
            <span class="spacer"></span>
            <button type="button" class="icon-button ghost" title={t('templates.duplicateBlock')} aria-label={t('templates.duplicateBlock')} disabled={template.blocks.length >= 64} onclick={() => selected !== null && duplicate(selected)}><Copy size={16} /></button>
            <button type="button" class="icon-button ghost delete" title={t('templates.removeBlock')} aria-label={t('templates.removeBlock')} disabled={template.blocks.length <= 1} onclick={() => selected !== null && remove(selected)}><Trash2 size={16} /></button>
          </header>

          {#if alignable.includes(current.type)}{@render alignControl('align' in current ? current.align : undefined)}{/if}

          {#if current.type === 'heading'}
            <label class="checkbox"><input type="checkbox" checked={current.text !== undefined} onchange={event => patch({ text: event.currentTarget.checked ? '{{document.kind}}' : undefined })} />{t('templates.customTitle')}</label>
            {#if current.text !== undefined}
              <div class="field">
                <input bind:this={contentInput} aria-label={t('templates.customTitle')} value={current.text} maxlength={20000} aria-invalid={textInvalid(current.text)} oninput={event => patch({ text: event.currentTarget.value })} />
                {@render insertMenu('text')}
              </div>
            {:else}<p class="field-help">{t('templates.defaultTitleHint')}</p>{/if}
          {:else if current.type === 'text'}
            <div class="field">
              <label class="field-label" for={`${id}-content`}>{t('templates.content')}</label>
              <textarea bind:this={contentInput} id={`${id}-content`} rows="5" value={current.content} maxlength={20000} aria-invalid={textInvalid(current.content)} oninput={event => patch({ content: event.currentTarget.value })}></textarea>
              {@render insertMenu('content')}
            </div>
          {:else if current.type === 'footer'}
            <label class="checkbox"><input type="checkbox" checked={current.content !== undefined} onchange={event => patch({ content: event.currentTarget.checked ? t('print.thankYou') : undefined })} />{t('templates.customFooter')}</label>
            {#if current.content !== undefined}
              <div class="field">
                <textarea bind:this={contentInput} aria-label={t('templates.customFooter')} rows="3" value={current.content} maxlength={20000} aria-invalid={textInvalid(current.content)} oninput={event => patch({ content: event.currentTarget.value })}></textarea>
                {@render insertMenu('content')}
              </div>
            {:else}<p class="field-help">{t('templates.defaultFooterHint')}</p>{/if}
          {/if}
          {#if current.type === 'lines'}
            <label class="checkbox"><input type="checkbox" checked={!!current.framed} onchange={event => patch({ framed: event.currentTarget.checked || undefined })} />{t('templates.framed')}</label>
          {:else if current.type === 'balance'}<p class="field-help">{t('templates.balanceHint')}</p>{/if}
          {#if blockInvalid(current)}<p class="field-error" role="alert">{t('templates.invalidField')}</p>{/if}

          {#if options}
            <div class="field">
              <span class="field-label">{t(current.type === 'lines' ? 'templates.columns' : 'templates.showOnPaper')}</span>
              <ul class="choice-list">
                {#each options.current as item, index (item)}
                  <li class="on">
                    <label class="checkbox"><input type="checkbox" checked onchange={() => toggleChoice(options.key, options.current, item)} />{choiceLabel(current, item)}</label>
                    <span class="choice-move">
                      <button type="button" class="icon-button ghost" aria-label={`${t('templates.moveUp')} ${choiceLabel(current, item)}`} disabled={index === 0} onclick={() => moveChoice(options.key, options.current, index, -1)}><ChevronUp size={14} /></button>
                      <button type="button" class="icon-button ghost" aria-label={`${t('templates.moveDown')} ${choiceLabel(current, item)}`} disabled={index === options.current.length - 1} onclick={() => moveChoice(options.key, options.current, index, 1)}><ChevronDown size={14} /></button>
                    </span>
                  </li>
                {/each}
                {#each options.all.filter(item => !options.current.includes(item)) as item (item)}
                  <li><label class="checkbox"><input type="checkbox" onchange={() => toggleChoice(options.key, options.current, item)} />{choiceLabel(current, item)}</label></li>
                {/each}
              </ul>
              {#if fieldWarning}<span class="field-error" role="alert">{t('templates.lastField')}</span>{/if}
            </div>
          {/if}
          {#if current.type === 'totals'}
            <label class="checkbox"><input type="checkbox" checked={!!current.words} onchange={event => patch({ words: event.currentTarget.checked })} />{t('templates.words')}</label>
          {/if}
        {/if}
      </fieldset>
    </aside>
  {/if}
</div>

<style>
  .builder {
    display: grid; grid-template-columns: 250px minmax(0, 1fr) 300px; grid-template-rows: auto minmax(0, 1fr);
    height: max(560px, calc(100vh - 15.5rem)); border: 1px solid var(--border); border-radius: var(--radius-lg); background: var(--surface); box-shadow: var(--shadow-sm); overflow: hidden;
  }
  .builder.json-mode { grid-template-columns: minmax(320px, 1fr) minmax(0, 1.2fr); }
  .builder-bar { grid-column: 1 / -1; display: flex; align-items: center; gap: .75rem; flex-wrap: wrap; padding: .5rem .75rem; border-bottom: 1px solid var(--border); background: var(--surface-alt); }
  .status { display: inline-flex; align-items: center; gap: .35rem; font-size: .84rem; color: var(--danger); font-weight: 560; }
  .status.ok { color: var(--success); }
  .status.ok::before { content: ''; width: 7px; height: 7px; border-radius: 50%; background: currentColor; }
  .zoom { display: inline-flex; align-items: center; gap: .1rem; }
  .zoom .icon-button { width: 32px; height: 32px; min-height: 32px; }
  .zoom .icon-button[aria-pressed='true'] { color: var(--primary); background: var(--primary-soft); }
  .zoom-value { min-width: 3.2rem; text-align: center; font-variant-numeric: tabular-nums; font-size: .85rem; color: var(--muted); }
  .pane { min-height: 0; overflow-y: auto; background: var(--surface); }
  .pane-header { display: flex; align-items: baseline; justify-content: space-between; padding: .9rem 1rem .5rem; }
  .pane-header h3, .inspector-head h3 { font-size: .95rem; }

  /* Outline */
  .outline-pane { border-inline-end: 1px solid var(--border); display: flex; flex-direction: column; }
  .page-row { margin: 0 .6rem .5rem; justify-content: flex-start; gap: .65rem; text-align: start; box-shadow: none; padding: .55rem .65rem; border-style: dashed; }
  .page-row span, .outline-text { display: grid; min-width: 0; line-height: 1.3; }
  .page-row small, .outline-text small { color: var(--muted); font-weight: 400; font-size: .78rem; }
  .page-row[aria-pressed='true'] { border-style: solid; border-color: var(--primary); background: var(--primary-soft); color: var(--primary); }
  .outline { list-style: none; margin: 0; padding: 0 .6rem; display: grid; gap: 4px; }
  .outline li { position: relative; display: flex; align-items: center; border-radius: var(--radius); border: 1px solid transparent; transition: background 120ms ease, border-color 120ms ease, opacity 120ms ease; }
  .outline li:hover { background: var(--surface-alt); }
  .outline li.selected { background: var(--primary-soft); border-color: color-mix(in srgb, var(--primary) 40%, transparent); }
  .outline li.dragging { opacity: .4; }
  .outline li.drop-before::before, .outline li.drop-after::after { content: ''; position: absolute; inset-inline: 4px; height: 3px; border-radius: 2px; background: var(--primary); }
  .outline li.drop-before::before { top: -4px; }
  .outline li.drop-after::after { bottom: -4px; }
  .outline-item { flex: 1; min-width: 0; justify-content: flex-start; gap: .5rem; padding: .45rem .4rem; border: 0; background: transparent; box-shadow: none; text-align: start; }
  .outline-item:hover:not(:disabled) { background: transparent; }
  .outline li.selected .outline-item strong { color: var(--primary); }
  .grip { color: var(--muted); cursor: grab; opacity: .5; display: grid; flex-shrink: 0; }
  .outline li:hover .grip { opacity: 1; }
  .block-icon { display: grid; place-items: center; width: 28px; height: 28px; border-radius: 7px; background: var(--surface-alt); color: var(--primary); border: 1px solid var(--border); flex-shrink: 0; }
  .outline-actions { display: flex; opacity: 0; transition: opacity 120ms ease; padding-inline-end: .15rem; }
  .outline li:hover .outline-actions, .outline li.selected .outline-actions, .outline-actions:focus-within { opacity: 1; }
  .outline-actions .icon-button { width: 26px; height: 26px; min-height: 26px; padding: 4px; }
  .add-area { padding: .75rem .6rem 1rem; margin-top: auto; position: sticky; bottom: 0; background: linear-gradient(transparent, var(--surface) 25%); }
  .add-toggle { width: 100%; border-style: dashed; box-shadow: none; color: var(--primary); }
  .palette { display: grid; grid-template-columns: repeat(2, minmax(0, 1fr)); gap: .4rem; margin-top: .5rem; animation: rise-in 160ms ease both; }
  .palette button { flex-direction: column; gap: .3rem; padding: .6rem .3rem; font-size: .82rem; min-height: 64px; }
  .palette button :global(svg) { color: var(--primary); }
  .palette button:hover:not(:disabled) { border-color: var(--primary); background: var(--primary-soft); }

  /* Stage */
  .stage {
    position: relative; min-height: 0; overflow: auto; padding: 1.75rem; display: grid; justify-items: center; align-content: start;
    background: radial-gradient(circle at 1px 1px, var(--canvas-dot) 1px, transparent 0) 0 0 / 18px 18px, var(--canvas);
  }
  .sheet-wrap { position: relative; flex-shrink: 0; }
  .sheet { position: absolute; top: 0; left: 0; transform-origin: top left; background: white; box-shadow: 0 1px 2px rgb(0 0 0 / 12%), 0 18px 40px -16px rgb(0 0 0 / 35%); }
  .sheet.receipt { --tooth: 6px; mask: linear-gradient(black, black) top / 100% calc(100% - var(--tooth)) no-repeat, conic-gradient(from 135deg at 50% 0, black 90deg, transparent 0) bottom / calc(var(--tooth) * 2) var(--tooth) repeat-x; }
  .sheet iframe { display: block; width: 100%; height: 100%; border: 0; background: white; }
  .stage-error { position: absolute; inset-inline: 1.5rem; top: 1.5rem; box-shadow: var(--shadow); }

  /* Inspector */
  .inspector { border-inline-start: 1px solid var(--border); display: flex; flex-direction: column; }
  .inspector .inspector-tabs { width: auto; margin: .75rem .9rem 0; display: grid; grid-template-columns: 1fr 1fr; }
  .inspector-body { border: 0; padding: 1rem .9rem 1.5rem; display: flex; flex-direction: column; gap: 1.1rem; }
  .inspector-head { display: flex; align-items: center; gap: .55rem; }
  .inspector-head .delete:hover:not(:disabled) { color: var(--danger); background: var(--danger-soft); }
  .inspector-empty { display: grid; justify-items: center; gap: .6rem; padding: 2.5rem .5rem; text-align: center; color: var(--muted); }
  .inspector-empty :global(svg) { opacity: .5; }
  .inspector-body .segmented { width: 100%; }
  .inspector-body .segmented button, .inspector-tabs button { flex: 1; padding-inline: .4rem; font-size: .85rem; }
  .paper-choice { display: grid; grid-template-columns: 1fr 1fr 1fr; gap: .5rem; }
  .paper-choice button { flex-direction: column; gap: .2rem; padding: .8rem .4rem; min-height: 96px; font-weight: 600; }
  .paper-choice button small { color: var(--muted); font-weight: 400; font-size: .76rem; }
  .paper-choice button :global(svg) { color: var(--muted); }
  .paper-choice button[aria-pressed='true'] { border-color: var(--primary); background: var(--primary-soft); color: var(--primary); box-shadow: 0 0 0 1px var(--primary) inset; }
  .paper-choice button[aria-pressed='true'] :global(svg) { color: var(--primary); }
  .margins { display: grid; grid-template-columns: 1fr 1fr; gap: .5rem; }
  .margin-input { display: grid; gap: .2rem; font-size: .8rem; color: var(--muted); font-weight: 500; }
  .margin-input input { font-variant-numeric: tabular-nums; }
  .choice-list { list-style: none; margin: 0; padding: 0; border: 1px solid var(--border); border-radius: var(--radius); overflow: hidden; }
  .choice-list li { display: flex; align-items: center; justify-content: space-between; gap: .25rem; padding: 0 .35rem 0 .65rem; border-bottom: 1px solid var(--border); background: var(--surface-alt); color: var(--muted); }
  .choice-list li.on { background: var(--surface); color: var(--text); }
  .choice-list li:last-child { border-bottom: 0; }
  .choice-list .checkbox { flex: 1; min-height: 34px; font-weight: 450; font-size: .9rem; }
  .choice-move { display: flex; }
  .choice-move .icon-button { width: 26px; height: 26px; min-height: 26px; padding: 4px; }
  .insert-field { color: var(--primary); font-size: .85rem; }

  /* JSON */
  .json-pane { display: flex; flex-direction: column; gap: .5rem; padding: 1rem; border-inline-end: 1px solid var(--border); }
  .json-pane .template-json { flex: 1; min-height: 320px; resize: none; }
  .field-list { columns: 2; font-size: .8rem; padding-inline-start: 1rem; }

  @media (max-width: 1280px) {
    .builder { grid-template-columns: 270px minmax(0, 1fr); grid-template-rows: auto minmax(0, 1fr) auto; }
    .inspector { grid-column: 1; grid-row: 3; border-inline-start: 0; border-top: 1px solid var(--border); border-inline-end: 1px solid var(--border); max-height: 50vh; }
    .stage { grid-row: 2 / 4; grid-column: 2; }
  }
  @media (max-width: 850px) {
    .builder, .builder.json-mode { grid-template-columns: minmax(0, 1fr); grid-template-rows: auto; height: auto; }
    .pane, .inspector { grid-column: 1; grid-row: auto; border-inline: 0; border-bottom: 1px solid var(--border); max-height: none; }
    .stage { grid-column: 1; grid-row: auto; min-height: 480px; padding: 1rem; }
    .outline-actions { opacity: 1; }
  }
</style>
