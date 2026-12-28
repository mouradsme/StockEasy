<script lang="ts">
  import { FilePlus2, FileText, Receipt } from 'lucide-svelte';
  import { locale, t } from '../lib/i18n.svelte';
  import { render, sampleData, templatePresets, type TemplatePreset } from '../lib/print';
  import Dialog from '../lib/ui/Dialog.svelte';
  import { templateKinds, type TemplateKind } from './TemplateEditor.svelte';

  let { open = $bindable(false), initialKind = null, onpick }: {
    open?: boolean;
    initialKind?: TemplateKind | null;
    onpick: (choice: { preset: TemplatePreset | null; kind: TemplateKind }) => void;
  } = $props();

  let filter = $state<TemplateKind | null>(null);
  $effect(() => { if (open) filter = initialKind; });
  const visible = $derived(templatePresets.filter(preset => templateKinds().includes(preset.kind) && (filter === null || preset.kind === filter)));
  const mm = 96 / 25.4;
  const thumbWidth = 196;

  function kindLabel(kind: TemplateKind) { return t(kind === 'zreport' ? 'registers.report' : `documents.${kind}`); }
  function thumbnail(preset: TemplatePreset): string {
    try {
      const data = sampleData(preset.kind === 'zreport' ? 'ticket' : preset.kind, locale.code);
      if (preset.kind === 'zreport') { data.document.kind = 'zreport'; data.customer = null; }
      return render(preset.template, data, locale.code);
    } catch { return ''; }
  }
  function choose(preset: TemplatePreset | null) {
    open = false;
    onpick({ preset, kind: preset?.kind ?? filter ?? 'invoice' });
  }
</script>

<Dialog bind:open title={t('templates.chooseStart')} wide>
  <p class="muted intro">{t('templates.chooseStartHint')}</p>
  <div class="filters" role="group" aria-label={t('templates.kind')}>
    <button type="button" aria-pressed={filter === null} onclick={() => filter = null}>{t('common.all')}</button>
    {#each templateKinds() as kind}<button type="button" aria-pressed={filter === kind} onclick={() => filter = kind}>{kindLabel(kind)}</button>{/each}
  </div>
  <ul class="gallery">
    <li>
      <button type="button" class="card blank" onclick={() => choose(null)}>
        <span class="thumb blank-thumb"><FilePlus2 size={30} /></span>
        <span class="card-text"><strong>{t('templates.blankStart')}</strong><small>{t('templates.blankStartHint')}</small></span>
      </button>
    </li>
    {#each visible as preset (preset.id)}
      {@const width = (preset.template.paper === '80mm' ? 80 : 210) * mm}
      {@const scale = preset.template.paper === '80mm' ? 150 / width : thumbWidth / width}
      <li>
        <button type="button" class="card" onclick={() => choose(preset)}>
          <span class="thumb" aria-hidden="true">
            {#if open}<iframe title="" tabindex="-1" sandbox="" srcdoc={thumbnail(preset)} style:width={`${width}px`} style:height={`${240 / scale}px`} style:transform={`translateX(-50%) scale(${scale})`}></iframe>{/if}
          </span>
          <span class="card-text">
            <strong>{t(`templates.presets.${preset.id}.name`)}</strong>
            <small>{t(`templates.presets.${preset.id}.description`)}</small>
            <span class="tags">
              <span class="badge">{kindLabel(preset.kind)}</span>
              <span class="badge">{#if preset.template.paper !== '80mm'}<FileText size={12} />{t(preset.template.paper === 'A5' ? 'templates.a5' : 'templates.a4')}{:else}<Receipt size={12} />{t('templates.receipt')}{/if}</span>
            </span>
          </span>
        </button>
      </li>
    {/each}
  </ul>
</Dialog>

<style>
  .intro { margin-top: -.25rem; }
  .filters { display: flex; flex-wrap: wrap; gap: .35rem; margin-bottom: 1rem; }
  .filters button { min-height: 32px; padding: .25rem .75rem; border-radius: 999px; font-size: .85rem; box-shadow: none; }
  .filters button[aria-pressed='true'] { background: var(--primary); border-color: var(--primary); color: var(--on-primary); }
  .gallery { list-style: none; margin: 0; padding: 0; display: grid; grid-template-columns: repeat(auto-fill, minmax(196px, 1fr)); gap: .9rem; }
  .card { width: 100%; height: 100%; flex-direction: column; align-items: stretch; justify-content: flex-start; gap: 0; padding: 0; overflow: hidden; text-align: start; border-radius: var(--radius-lg); font-weight: 400; }
  .card:hover:not(:disabled) { border-color: var(--primary); background: var(--surface); box-shadow: 0 8px 22px -12px color-mix(in srgb, var(--primary) 60%, transparent); }
  .thumb { position: relative; display: flex; justify-content: center; height: 240px; overflow: hidden; background: radial-gradient(circle at 1px 1px, var(--canvas-dot) 1px, transparent 0) 0 0 / 14px 14px, var(--canvas); border-bottom: 1px solid var(--border); pointer-events: none; }
  .thumb iframe { position: absolute; top: 12px; left: 50%; transform-origin: top center; border: 0; background: white; box-shadow: 0 6px 18px -6px rgb(0 0 0 / 35%); }
  .blank-thumb { align-items: center; color: var(--primary); }
  .card-text { display: grid; gap: .3rem; padding: .75rem .85rem .9rem; }
  .card-text strong { font-family: var(--font-heading); font-weight: 750; }
  .card-text small { color: var(--muted); line-height: 1.4; }
  .tags { display: flex; flex-wrap: wrap; gap: .3rem; margin-top: .2rem; }
</style>
