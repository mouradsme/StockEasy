<script lang="ts">
  import { Printer, Minus, Plus, X } from 'lucide-svelte';
  import Dialog from '../lib/ui/Dialog.svelte';
  import { t } from '../lib/i18n.svelte';
  import { errorMessage } from '../lib/errors';
  import { can } from '../lib/session.svelte';
  import { saveSettings, settings } from '../lib/settings.svelte';
  import { preview, listPrinters, printerFor, printSilently, type Printer as PrinterInfo } from '../lib/printPreview.svelte';

  const uid = $props.id();
  let open = $state(false);
  let printers = $state<PrinterInfo[]>([]);
  let printer = $state('');
  let copies = $state(1);
  let direct = $state(false);
  let busy = $state(false);
  let loading = $state(false);
  let error = $state('');
  const request = $derived(preview.request);

  $effect(() => {
    const current = request;
    if (!current) { open = false; return; }
    open = true; error = ''; copies = 1; direct = false; loading = true;
    listPrinters().then(list => {
      if (preview.request !== current) return;
      printers = list;
      const saved = printerFor(current.paper);
      printer = list.some(item => item.name === saved) ? saved : list.find(item => item.isDefault)?.name ?? list[0]?.name ?? '';
    }).catch(cause => { error = errorMessage(cause); }).finally(() => { loading = false; });
  });

  function finish() {
    const current = preview.request;
    preview.request = null;
    current?.resolve();
  }
  async function print() {
    const current = preview.request;
    if (!current || busy) return;
    busy = true; error = '';
    try {
      await printSilently(current.html, printer, copies);
      if (direct && can('settings.edit')) {
        const key = current.paper === 'ticket' ? 'printing.ticketPrinter' : 'printing.documentPrinter';
        await saveSettings({ ...settings.values, 'printing.direct': '1', [key]: printer }).catch(() => {});
      }
      finish();
    } catch (cause) { error = errorMessage(cause); }
    finally { busy = false; }
  }
</script>

<Dialog bind:open title={t('printer.previewTitle')} wide {busy} onclose={() => { if (preview.request) finish(); }}>
  {#if request}
    <div class="preview-layout">
      <div class="paper-area" class:ticket={request.paper === 'ticket'}>
        <iframe title={t('printer.previewTitle')} sandbox="" srcdoc={request.html} class:page={request.paper === 'page'}></iframe>
      </div>
      <div class="preview-side">
        {#if error}<p class="alert error" role="alert">{error}</p>{/if}
        {#if loading}<p role="status">{t('common.loading')}</p>
        {:else if !printers.length}<p class="alert warning" role="alert">{t('printer.noPrinter')}</p>
        {:else}
          <div class="field"><label for={`${uid}-printer`}>{t('printer.printer')}</label><select id={`${uid}-printer`} bind:value={printer} disabled={busy}>{#each printers as item (item.name)}<option value={item.name}>{item.name}{item.isDefault ? ` (${t('printer.windowsDefault')})` : ''}</option>{/each}</select></div>
          <div class="field"><span>{t('printer.copies')}</span><div class="stepper">
            <button type="button" class="step" aria-label={t('printer.fewerCopies')} disabled={busy || copies <= 1} onclick={() => copies--}><Minus size={20} /></button>
            <output aria-live="polite">{copies}</output>
            <button type="button" class="step" aria-label={t('printer.moreCopies')} disabled={busy || copies >= 20} onclick={() => copies++}><Plus size={20} /></button>
          </div></div>
          {#if can('settings.edit')}<label class="checkbox"><input type="checkbox" bind:checked={direct} disabled={busy} />{t('printer.rememberDirect')}</label>{/if}
        {/if}
        <button type="button" class="primary big print" disabled={busy || loading || !printers.length} onclick={print}><Printer size={22} />{t(busy ? 'printer.printing' : 'printer.printNow')}</button>
        <button type="button" disabled={busy} onclick={finish}><X size={18} />{t('common.cancel')}</button>
      </div>
    </div>
  {/if}
</Dialog>

<style>
  .preview-layout { display: grid; grid-template-columns: minmax(0, 1fr) 16rem; gap: 1.25rem; align-items: start; }
  .paper-area { display: flex; justify-content: center; padding: 1rem; background: var(--canvas); border-radius: var(--radius); max-height: 68vh; overflow: auto; }
  iframe { display: block; border: 0; background: white; box-shadow: var(--shadow); width: 320px; height: 62vh; }
  iframe.page { width: 794px; height: 1123px; zoom: .55; }
  .preview-side { display: grid; gap: 1rem; }
  .stepper { display: flex; align-items: center; gap: .5rem; }
  .stepper output { min-width: 2.5rem; text-align: center; font-size: 1.3rem; font-weight: 700; }
  .step { width: 44px; padding: 0; }
  .print { min-height: 52px; font-size: 1.1rem; }
  @media (max-width: 760px) { .preview-layout { grid-template-columns: 1fr; } }
</style>
