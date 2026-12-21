<script lang="ts">
  import { Download, FileUp, Trees } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { errorMessage } from '../../lib/errors';
  import { t } from '../../lib/i18n.svelte';
  import Dialog from '../../lib/ui/Dialog.svelte';
  import { catalogSize, parseCatalog, woodCatalog, type Catalog } from '../../lib/catalog/woodCatalog';

  /** Imports the built-in wood and panel catalogue, or a catalogue file in the same JSON format. */
  let { open = $bindable(false), ondone }: { open?: boolean; ondone?: () => void } = $props();
  let pending = $state(false);
  let error = $state('');
  let result = $state<{ brands: number; categories: number; items: number; variants: number } | null>(null);
  let fileInput = $state<HTMLInputElement>();

  $effect(() => { if (open) { error = ''; result = null; } });

  async function run(catalog: Catalog) {
    if (pending) return;
    pending = true; error = ''; result = null;
    try { result = await execute('import_catalog', { ...catalog }); ondone?.(); }
    catch (cause) { error = errorMessage(cause); }
    finally { pending = false; }
  }
  async function fromFile(event: Event) {
    const file = (event.currentTarget as HTMLInputElement).files?.[0];
    if (!file) return;
    try { await run(parseCatalog(await file.text())); }
    catch (cause) { error = errorMessage(cause instanceof SyntaxError ? new Error('errors.invalidCatalog') : cause); }
    finally { if (fileInput) fileInput.value = ''; }
  }
</script>

<Dialog bind:open title={t('products.importCatalog')} busy={pending}>
  <div class="import">
    <p class="field-help">{t('products.importHelp')}</p>
    <button type="button" class="choice" disabled={pending} onclick={() => void run(woodCatalog)}>
      <Trees size={26} />
      <span><strong>{t('products.woodCatalog')}</strong><small>{t('products.woodCatalogHint', { categories: woodCatalog.categories.length, products: catalogSize(woodCatalog), brands: woodCatalog.brands.length })}</small></span>
      <Download size={18} />
    </button>
    <button type="button" class="choice" disabled={pending} onclick={() => fileInput?.click()}>
      <FileUp size={26} />
      <span><strong>{t('products.catalogFile')}</strong><small>{t('products.catalogFileHint')}</small></span>
    </button>
    <input bind:this={fileInput} type="file" accept=".json,application/json" hidden onchange={fromFile} />
    {#if pending}<p role="status">{t('common.saving')}</p>{/if}
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}
    {#if result}<p class="alert success" role="status">{t('products.importDone', result)}</p>{/if}
  </div>
  {#snippet footer()}<button type="button" onclick={() => open = false} disabled={pending}>{t('common.close')}</button>{/snippet}
</Dialog>

<style>
  .import { display: flex; flex-direction: column; gap: .75rem; min-width: min(440px, 82vw); }
  .choice { display: flex; align-items: center; gap: .9rem; justify-content: flex-start; text-align: start; padding: .9rem 1rem; min-height: 4.5rem; }
  .choice span { flex: 1; display: flex; flex-direction: column; gap: .2rem; }
  .choice small { color: var(--muted); font-weight: 400; }
</style>
