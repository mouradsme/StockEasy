<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { Sparkles, Store, Coins, ShoppingBasket, Printer, Palette, PartyPopper, ArrowLeft, ArrowRight, Check, X, RefreshCw, Package, Trees } from 'lucide-svelte';
  import ImportCatalogDialog from './parts/ImportCatalogDialog.svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can, session } from '../lib/session.svelte';
  import { saveSettings } from '../lib/settings.svelte';
  import { refreshRegister } from '../lib/register.svelte';
  import { navigate } from '../lib/router.svelte';
  import { closeWizard } from '../lib/wizard.svelte';
  import { listPrinters, type Printer as PrinterInfo } from '../lib/printPreview.svelte';
  import MoneyInput from '../lib/ui/MoneyInput.svelte';
  import ToggleRow from '../lib/ui/ToggleRow.svelte';
  import LookChoices from './parts/LookChoices.svelte';

  const steps = [
    { id: 'welcome', icon: Sparkles },
    { id: 'shop', icon: Store },
    { id: 'money', icon: Coins },
    { id: 'selling', icon: ShoppingBasket },
    { id: 'catalog', icon: Trees },
    { id: 'printing', icon: Printer },
    { id: 'look', icon: Palette },
    { id: 'done', icon: PartyPopper },
  ] as const;
  const uid = $props.id();
  let element = $state<HTMLDialogElement>();
  let heading = $state<HTMLElement>();
  let index = $state(0);
  let values = $state<Record<string, string>>({});
  let ready = $state(false);
  let pending = $state(false);
  let error = $state('');
  let printers = $state<PrinterInfo[]>([]);
  let importing = $state(false);
  let imported = $state(false);
  const step = $derived(steps[index]);
  // Progress counts only the question steps, not the welcome and final screens.
  const questions = steps.length - 2;
  const flag = (key: string) => () => values[key] === '1';
  const salesOnly = (id: string) => id === 'selling' && session.noRegisters ? 'NoRegisters' : '';
  const setFlag = (key: string) => (next: boolean) => { values[key] = next ? '1' : '0'; };

  async function findPrinters() { try { printers = await listPrinters(); } catch { printers = []; } }
  onMount(() => {
    element?.showModal();
    void findPrinters();
    execute<Record<string, string>>('get_settings').then(result => { values = result; ready = true; }).catch(cause => { error = errorMessage(cause); });
  });
  async function persist(done: boolean) {
    if (!ready || !can('settings.edit')) return;
    await saveSettings({ ...values, ...(done ? { 'setup.wizardDone': '1' } : {}) });
    if (done) values['setup.wizardDone'] = '1';
  }
  async function go(target: number) {
    if (pending) return;
    const form = element?.querySelector('form');
    if (target > index && form && !form.reportValidity()) return;
    pending = true; error = '';
    try {
      // Each answer is kept as soon as the person moves on, so closing half-way loses nothing.
      if (target > index && index > 0) await persist(target === steps.length - 1);
      if (target === steps.length - 1) await refreshRegister().catch(() => {});
      index = target;
      await tick(); heading?.focus();
    } catch (cause) { error = errorMessage(cause); }
    finally { pending = false; }
  }
  async function later() {
    if (pending) return;
    pending = true; error = '';
    try { await persist(true); finish(); }
    catch (cause) { error = errorMessage(cause); pending = false; }
  }
  function finish(route?: 'pos' | 'products') {
    element?.close();
    closeWizard();
    if (route) navigate(route);
  }
</script>

<ImportCatalogDialog bind:open={importing} ondone={() => imported = true} />
<dialog bind:this={element} class="wizard" aria-labelledby={`${uid}-title`} oncancel={(event) => { event.preventDefault(); void later(); }}>
  <header class="wizard-head">
    <div class="wizard-brand"><Sparkles size={20} />{t('wizard.title')}</div>
    {#if index > 0 && index < steps.length - 1}<span class="wizard-count">{t('wizard.stepOf', { step: index, total: questions })}</span>{/if}
    <button type="button" class="ghost" onclick={() => void later()} disabled={pending}><X size={18} />{t(index === steps.length - 1 ? 'common.close' : 'wizard.later')}</button>
  </header>
  <ol class="wizard-steps" aria-label={t('wizard.progress')}>
    {#each steps.slice(1, -1) as item, position (item.id)}
      <li class:done={position + 1 < index} class:current={position + 1 === index} aria-current={position + 1 === index ? 'step' : undefined}>
        <span class="dot">{#if position + 1 < index}<Check size={14} />{:else}{position + 1}{/if}</span><span class="dot-label">{t(`wizard.step_${item.id}${salesOnly(item.id)}`)}</span>
      </li>
    {/each}
  </ol>

  <form class="wizard-body" onsubmit={(event) => { event.preventDefault(); void go(index + 1); }}>
    <div class="wizard-title">
      <span class="wizard-icon" aria-hidden="true"><step.icon size={30} /></span>
      <div><h2 id={`${uid}-title`} tabindex="-1" bind:this={heading}>{t(`wizard.title_${step.id}${salesOnly(step.id)}`)}</h2><p>{t(`wizard.intro_${step.id}`)}</p></div>
    </div>
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}
    {#if !ready && index > 0}<p role="status">{t('common.loading')}</p>
    {:else if step.id === 'welcome'}
      <ul class="wizard-list">
        <li><Store size={20} />{t('wizard.welcome_1')}</li>
        <li><ShoppingBasket size={20} />{t('wizard.welcome_2')}</li>
        <li><Printer size={20} />{t('wizard.welcome_3')}</li>
      </ul>
      <p class="field-help">{t('wizard.welcomeNote')}</p>
    {:else if step.id === 'shop'}
      <div class="form-grid">
        <div class="field-block full"><label class="field">{t('settings.companyName')}<input aria-describedby={`${uid}-help1`} bind:value={values['company.name']} maxlength={10000} autocomplete="organization" placeholder={t('wizard.shopNameExample')} /></label><small class="field-help" id={`${uid}-help1`}>{t('settings.companyNameHelp')}</small></div>
        <label class="field">{t('settings.phone')}<input type="tel" bind:value={values['company.phone']} maxlength={10000} autocomplete="tel" /></label>
        <label class="field">{t('settings.email')} <small class="field-help">({t('common.optional')})</small><input type="email" bind:value={values['company.email']} maxlength={10000} autocomplete="email" /></label>
        <label class="field full">{t('settings.address')}<textarea bind:value={values['company.address']} maxlength={10000} autocomplete="street-address" rows="2"></textarea></label>
      </div>
    {:else if step.id === 'money'}
      <div class="form-grid">
        <div class="field-block"><label class="field">{t('settings.currencySymbol')}<input aria-describedby={`${uid}-help2`} bind:value={values['currency.symbol']} maxlength={16} required /></label><small class="field-help" id={`${uid}-help2`}>{t('settings.currencySymbolHelp')}</small></div>
        <div class="field"><MoneyInput label={t('settings.defaultTax')} bind:value={() => Number(values['products.defaultTax'] ?? '0'), (next) => values['products.defaultTax'] = String(next)} min={0} max={10000} /><small class="field-help">{t('wizard.taxHelp')}</small></div>
      </div>
    {:else if step.id === 'selling'}
      <div class="stack">
        {#if !session.noRegisters}<ToggleRow label={t('settings.autoRegister')} help={t('settings.autoRegisterHelp')} bind:checked={flag('registers.auto'), setFlag('registers.auto')} />{/if}
        <ToggleRow label={t('settings.autoPrintTicket')} help={t('settings.autoPrintTicketHelp')} bind:checked={flag('pos.autoPrint'), setFlag('pos.autoPrint')} />
        <ToggleRow label={t('settings.useBarcodes')} help={t('settings.useBarcodesHelp')} bind:checked={flag('products.useBarcodes'), setFlag('products.useBarcodes')} />
      </div>
    {:else if step.id === 'catalog'}
      <div class="stack">
        {#if can('products.edit')}<div><button type="button" onclick={() => importing = true}><Trees size={18} />{t('products.importCatalog')}</button></div>{/if}
        {#if imported}<p class="alert success" role="status">{t('wizard.catalogImported')}</p>{/if}
        <p class="field-help">{t('wizard.catalogNote')}</p>
      </div>
    {:else if step.id === 'printing'}
      <div class="stack">
        <div class="form-grid">
          {#each ['printing.ticketPrinter', 'printing.documentPrinter'] as key}<div class="field-block"><label class="field">{t(key === 'printing.ticketPrinter' ? 'printer.ticketPrinter' : 'printer.documentPrinter')}<select aria-describedby={`${uid}-help3-${key}`} bind:value={values[key]}><option value="">{t('printer.useDefault')}</option>{#each printers as item (item.name)}<option value={item.name}>{item.name}</option>{/each}{#if values[key] && !printers.some(item => item.name === values[key])}<option value={values[key]}>{values[key]}</option>{/if}</select></label><small class="field-help" id={`${uid}-help3-${key}`}>{t(key === 'printing.ticketPrinter' ? 'settings.ticketPrinterHelp' : 'settings.documentPrinterHelp')}</small></div>{/each}
        </div>
        <div><button type="button" onclick={() => void findPrinters()}><RefreshCw size={17} />{t('printer.refresh')}</button></div>
        <ToggleRow label={t('printer.direct')} help={t('printer.directHelp')} bind:checked={flag('printing.direct'), setFlag('printing.direct')} />
      </div>
    {:else if step.id === 'look'}
      <div class="stack">
        <section aria-labelledby={`${uid}-theme`}><h3 id={`${uid}-theme`}>{t('settings.theme')}</h3><LookChoices part="theme" /></section>
        <section aria-labelledby={`${uid}-size`}><h3 id={`${uid}-size`}>{t('settings.textSize')}</h3><LookChoices part="size" /></section>
      </div>
    {:else}
      <ul class="wizard-list done">
        <li><Check size={20} />{values['company.name']?.trim() ? t('wizard.doneShop', { name: values['company.name'].trim() }) : t('wizard.doneNoShop')}</li>
        {#if !session.noRegisters}<li><Check size={20} />{t(values['registers.auto'] === '1' ? 'wizard.doneAutoTill' : 'wizard.doneManualTill')}</li>{/if}
        <li><Check size={20} />{t(values['printing.direct'] === '1' ? 'wizard.doneDirect' : 'wizard.donePreview')}</li>
        <li><Check size={20} />{t('wizard.doneTemplates')}</li>
      </ul>
      <p class="field-help">{t('wizard.doneNote')}</p>
    {/if}

    <footer class="wizard-foot">
      {#if index === steps.length - 1}
        {#if can('products.edit')}<button type="button" onclick={() => finish('products')}><Package size={18} />{t('wizard.addProducts')}</button>{/if}
        <span class="spacer"></span>
        {#if can('pos.sell')}<button type="button" class="primary big" onclick={() => finish('pos')}><ShoppingBasket size={20} />{t('wizard.startSelling')}</button>
        {:else}<button type="button" class="primary big" onclick={() => finish()}><Check size={20} />{t('common.close')}</button>{/if}
      {:else}
        {#if index > 0}<button type="button" disabled={pending} onclick={() => void go(index - 1)}><ArrowLeft size={18} class="flip" />{t('common.back')}</button>{/if}
        <span class="spacer"></span>
        <button type="submit" class="primary big" disabled={pending || (!ready && index > 0)}>{t(pending ? 'common.saving' : index === 0 ? 'wizard.start' : index === steps.length - 2 ? 'wizard.finish' : 'common.next')}<ArrowRight size={20} class="flip" /></button>
      {/if}
    </footer>
  </form>
</dialog>

<style>
  .wizard { width: min(56rem, calc(100vw - 2rem)); max-height: calc(100vh - 2rem); padding: 0; border: 0; border-radius: calc(var(--radius) + 8px); background: var(--surface); color: var(--text); box-shadow: 0 24px 64px color-mix(in srgb, var(--text) 30%, transparent); display: flex; flex-direction: column; overflow: hidden; }
  .wizard:not([open]) { display: none; }
  .wizard::backdrop { background: color-mix(in srgb, var(--sidebar-bg) 70%, transparent); }
  .wizard-head { display: flex; align-items: center; gap: 1rem; padding: .9rem 1.4rem; border-bottom: 1px solid var(--border); background: var(--surface-alt); }
  .wizard-brand { display: flex; align-items: center; gap: .5rem; font: 800 1.05rem var(--font-heading); color: var(--primary); flex: 1; }
  .wizard-count { font-weight: 700; color: var(--muted); }
  .ghost { background: transparent; box-shadow: none; border-color: transparent; }
  .wizard-steps { display: flex; gap: .4rem; list-style: none; margin: 0; padding: 1rem 1.4rem .4rem; overflow-x: auto; }
  .wizard-steps li { display: flex; align-items: center; gap: .45rem; flex: 1; min-width: max-content; padding: .35rem .6rem; border-radius: 999px; color: var(--muted); font-weight: 600; font-size: .9rem; }
  .wizard-steps li.current { background: var(--primary-soft); color: var(--primary); font-weight: 800; }
  .wizard-steps li.done { color: var(--success); }
  .dot { display: grid; place-items: center; width: 1.7rem; height: 1.7rem; border-radius: 50%; border: 2px solid currentColor; font-size: .82rem; flex-shrink: 0; }
  .current .dot { background: var(--primary); border-color: var(--primary); color: var(--surface); }
  .done .dot { background: var(--success); border-color: var(--success); color: var(--surface); }
  .wizard-body { display: grid; gap: 1.2rem; padding: 1.2rem 1.4rem 0; overflow-y: auto; }
  .wizard-title { display: flex; gap: 1rem; align-items: flex-start; }
  .wizard-icon { display: grid; place-items: center; width: 3.6rem; height: 3.6rem; border-radius: 18px; background: var(--primary-soft); color: var(--primary); flex-shrink: 0; }
  .wizard-title h2 { font-size: 1.5rem; margin: 0 0 .3rem; outline: none; }
  .wizard-title p { margin: 0; color: var(--muted); line-height: 1.55; font-size: 1.02rem; }
  .wizard-list { display: grid; gap: .7rem; list-style: none; padding: 0; margin: 0; }
  .wizard-list li { display: flex; gap: .8rem; align-items: center; padding: .85rem 1rem; border-radius: var(--radius); background: var(--surface-alt); font-weight: 600; }
  .wizard-list :global(svg) { color: var(--primary); flex-shrink: 0; }
  .wizard-list.done :global(svg) { color: var(--success); }
  .stack { display: grid; gap: .9rem; }
  .stack h3 { font-size: 1.02rem; margin: 0 0 .6rem; }
  .wizard-foot { position: sticky; bottom: 0; display: flex; flex-wrap: wrap; gap: .75rem; align-items: center; margin: 0 -1.4rem; padding: 1rem 1.4rem; border-top: 1px solid var(--border); background: var(--surface); }
  .big { min-height: 3.2rem; padding-inline: 1.4rem; font-size: 1.05rem; }
  :global([dir='rtl']) .wizard :global(.flip) { transform: scaleX(-1); }
  @media (max-width: 640px) { .dot-label { display: none; } .wizard-steps li.current .dot-label { display: inline; } .wizard-foot > button { flex: 1; } }
</style>
