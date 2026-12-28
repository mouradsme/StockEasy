<script lang="ts">
  import { onMount } from 'svelte';
  import { Save, RefreshCw, DatabaseZap, Store, Coins, ShoppingBasket, Package, Printer, Wrench, Wand2, CircleCheck, CircleAlert, FileText, Undo2 } from 'lucide-svelte';
  import { loadDemoData, loadDemoSales, demoCompany } from '../lib/demo';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can, session } from '../lib/session.svelte';
  import { saveSettings } from '../lib/settings.svelte';
  import { refreshRegister } from '../lib/register.svelte';
  import { router, navigate, setNavigationGuard } from '../lib/router.svelte';
  import { listPrinters, type Printer as PrinterInfo } from '../lib/printPreview.svelte';
  import { openWizard } from '../lib/wizard.svelte';
  import QtyInput from '../lib/ui/QtyInput.svelte';
  import MoneyInput from '../lib/ui/MoneyInput.svelte';
  import ToggleRow from '../lib/ui/ToggleRow.svelte';

  const sections = [
    { id: 'shop', icon: Store },
    { id: 'money', icon: Coins },
    { id: 'sales', icon: ShoppingBasket },
    { id: 'stock', icon: Package },
    { id: 'printing', icon: Printer },
    { id: 'advanced', icon: Wrench },
  ] as const;
  type Section = typeof sections[number]['id'];
  const uid = $props.id();
  let section = $state<Section>(sections.some(item => item.id === router.params.tab) ? router.params.tab as Section : 'shop');
  let values = $state<Record<string, string>>({});
  let original = $state('');
  let loading = $state(true);
  let ready = $state(false);
  let pending = $state(false);
  let saved = $state(false);
  let error = $state('');
  let generation = 0;
  let printers = $state<PrinterInfo[]>([]);
  const editable = $derived(can('settings.edit'));
  const dirty = $derived(ready && JSON.stringify(values) !== original);
  async function findPrinters() { try { printers = await listPrinters(); } catch { printers = []; } }
  // Without cash registers, nothing on the sales tab or the wizard may speak of a till.
  const salesOnly = (id: string) => id === 'sales' && session.noRegisters ? 'NoRegisters' : '';
  const prefixes = ['ticket', 'delivery', 'invoice', 'credit', 'receipt'];
  const flag = (key: string) => () => values[key] === '1';
  const setFlag = (key: string) => (next: boolean) => { values[key] = next ? '1' : '0'; saved = false; };

  const showDemo = import.meta.env.DEV;
  let demoStock = $state(true);
  let demoCompanyFill = $state(true);
  let demoSales = $state(true);
  let demoPending = $state(false);
  let demoNotice = $state('');
  let demoError = $state('');
  async function seed() {
    if (demoPending || pending) return;
    demoPending = true; demoNotice = ''; demoError = '';
    try {
      const result = await loadDemoData({ withStock: demoStock && can('stock.adjust') });
      if (demoCompanyFill && can('settings.edit')) {
        const current = await execute<Record<string, string>>('get_settings');
        const missing = Object.fromEntries(Object.entries(demoCompany).filter(([key]) => !current[key]?.trim()));
        if (Object.keys(missing).length) { await saveSettings({ ...current, ...missing }); values = { ...current, ...missing }; original = JSON.stringify(values); }
      }
      demoNotice = t('settings.demoLoaded', { products: result.products, customers: result.customers, skipped: result.skipped });
      if (demoSales && can('documents.create') && can('documents.validate')) {
        const sales = await loadDemoSales();
        demoNotice += ` ${t('settings.demoSalesLoaded', { documents: sales.documents, debts: sales.debts })}`;
      }
    } catch (cause) { demoError = errorMessage(cause); }
    finally { demoPending = false; }
  }
  async function load() {
    const request = ++generation; loading = true; error = ''; saved = false;
    try { const result = await execute<Record<string, string>>('get_settings'); if (request === generation) { values = result; original = JSON.stringify(result); ready = true; } }
    catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => {
    void load(); void findPrinters();
    const release = setNavigationGuard(() => !dirty || window.confirm(t('common.unsavedChanges')));
    return () => { generation++; release(); };
  });
  function undo() { values = JSON.parse(original); saved = false; error = ''; }
  async function save(event?: SubmitEvent) {
    event?.preventDefault(); if (pending || !ready || !editable) return;
    const form = event?.currentTarget as HTMLFormElement | undefined;
    if (form && !form.checkValidity()) {
      // A field on another tab is wrong: open that tab so the person sees it.
      const invalid = form.querySelector<HTMLElement>(':invalid');
      const owner = invalid?.closest<HTMLElement>('[data-section]')?.dataset.section as Section | undefined;
      if (owner) { section = owner; queueMicrotask(() => form.reportValidity()); }
      return;
    }
    pending = true; saved = false; error = '';
    try { await saveSettings({ ...values }); original = JSON.stringify(values); await refreshRegister().catch(() => {}); saved = true; }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
  function choose(next: Section) { section = next; error = ''; }
  function keyNav(event: KeyboardEvent, index: number) {
    const step = event.key === 'ArrowDown' || event.key === 'ArrowRight' ? 1 : event.key === 'ArrowUp' || event.key === 'ArrowLeft' ? -1 : 0;
    if (!step) return;
    event.preventDefault();
    const next = sections[(index + step + sections.length) % sections.length];
    section = next.id;
    document.getElementById(`${uid}-tab-${next.id}`)?.focus();
  }
</script>

<div class="page settings-page">
  <header class="page-header"><h1>{t('settings.title')}</h1><button class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading || pending} onclick={() => void load()}><RefreshCw size={18} /></button></header>
  {#if loading}<p role="status">{t('common.loading')}</p>{:else if !ready}{#if error}<p class="alert error" role="alert">{error}</p>{/if}<button onclick={() => void load()}>{t('common.retry')}</button>{:else}
    <div class="settings-layout">
      <div class="section-tabs" role="tablist" aria-label={t('settings.title')} aria-orientation="vertical">
        {#each sections as item, index (item.id)}
          <button type="button" role="tab" id={`${uid}-tab-${item.id}`} aria-selected={section === item.id} aria-controls={`${uid}-panel`} tabindex={section === item.id ? 0 : -1} onclick={() => choose(item.id)} onkeydown={(event) => keyNav(event, index)}>
            <span class="tab-icon"><item.icon size={19} /></span>{t(`settings.tab_${item.id}${salesOnly(item.id)}`)}
          </button>
        {/each}
      </div>

      <form class="section-panel" onsubmit={save} novalidate>
        <div id={`${uid}-panel`} role="tabpanel" aria-labelledby={`${uid}-tab-${section}`}><fieldset class="plain" disabled={pending || !editable}>
          <!-- Every section stays in the form (hidden when not shown) so edits survive switching tabs. -->
          <div data-section="shop" hidden={section !== 'shop'} class="section-panel">
            <div class="section-intro"><Store size={26} /><div><h2>{t('settings.tab_shop')}</h2><p>{t('settings.intro_shop')}</p></div></div>
            <div class="section-card form-grid">
              <div class="field-block full"><label class="field">{t('settings.companyName')}<input aria-describedby={`${uid}-help1`} bind:value={values['company.name']} maxlength={10000} autocomplete="organization" /></label><small class="field-help" id={`${uid}-help1`}>{t('settings.companyNameHelp')}</small></div>
              <label class="field">{t('settings.phone')}<input type="tel" bind:value={values['company.phone']} maxlength={10000} autocomplete="tel" /></label>
              <label class="field">{t('settings.email')}<input type="email" bind:value={values['company.email']} maxlength={10000} autocomplete="email" /></label>
              <label class="field full">{t('settings.address')}<textarea bind:value={values['company.address']} maxlength={10000} autocomplete="street-address"></textarea></label>
            </div>
            <div class="section-card">
              <h3>{t('settings.legal')} <span class="badge">{t('common.optional')}</span></h3>
              <p class="field-help">{t('settings.legalHelp')}</p>
              <div class="form-grid">{#each ['nif', 'nis', 'rc', 'ai'] as field}<label class="field">{t(`settings.${field}`)}<input bind:value={values[`company.${field}`]} maxlength={10000} dir="ltr" /></label>{/each}</div>
            </div>
          </div>

          <div data-section="money" hidden={section !== 'money'} class="section-panel">
            <div class="section-intro"><Coins size={26} /><div><h2>{t('settings.tab_money')}</h2><p>{t('settings.intro_money')}</p></div></div>
            <div class="section-card form-grid">
              <div class="field-block"><label class="field">{t('settings.currencySymbol')}<input aria-describedby={`${uid}-help2`} bind:value={values['currency.symbol']} maxlength={16} required /></label><small class="field-help" id={`${uid}-help2`}>{t('settings.currencySymbolHelp')}</small></div>
              <div class="field-block"><label class="field">{t('settings.currencyCode')}<input aria-describedby={`${uid}-help3`} bind:value={values['currency.code']} maxlength={16} required dir="ltr" /></label><small class="field-help" id={`${uid}-help3`}>{t('settings.currencyCodeHelp')}</small></div>
              <div class="field-block"><label class="field">{t('settings.decimals')}<select aria-describedby={`${uid}-help4`} bind:value={values['currency.decimals']}>{#each ['0', '1', '2', '3', '4'] as decimals}<option value={decimals}>{decimals}</option>{/each}</select></label><small class="field-help" id={`${uid}-help4`}>{t('settings.decimalsHelp')}</small></div>
              <div class="field-block"><label class="field">{t('settings.measureDecimals')}<select bind:value={values['pos.measureDecimals']}>{#each ['0', '1', '2', '3', '4', '5', '6', '7', '8', '9'] as places}<option value={places}>{places}</option>{/each}</select></label><small class="field-help">{t('settings.measureDecimalsHelp')}</small></div>
            </div>
            <div class="section-card">
              <div class="field"><MoneyInput label={t('settings.defaultTax')} bind:value={() => Number(values['products.defaultTax'] ?? '0'), (next) => values['products.defaultTax'] = String(next)} min={0} max={10000} /><small class="field-help">{t('settings.defaultTaxHint')}</small></div>
            </div>
          </div>

          <div data-section="sales" hidden={section !== 'sales'} class="section-panel">
            <div class="section-intro"><ShoppingBasket size={26} /><div><h2>{t(`settings.tab_sales${salesOnly('sales')}`)}</h2><p>{t(`settings.intro_sales${salesOnly('sales')}`)}</p></div></div>
            {#if !session.noRegisters}<ToggleRow label={t('settings.autoRegister')} help={t('settings.autoRegisterHelp')} bind:checked={flag('registers.auto'), setFlag('registers.auto')} disabled={pending || !editable} />{/if}
            {#if !session.noRegisters && values['registers.auto'] !== '1'}<ToggleRow label={t('settings.blindClose')} help={t('settings.blindCloseHelp')} bind:checked={flag('registers.blindClose'), setFlag('registers.blindClose')} disabled={pending || !editable} />{/if}
            <ToggleRow label={t('settings.autoPrintTicket')} help={t('settings.autoPrintTicketHelp')} bind:checked={flag('pos.autoPrint'), setFlag('pos.autoPrint')} disabled={pending || !editable} />
            <div class="section-card">
              <div class="field-block"><label class="field">{t('settings.reminderDays')}<input aria-describedby={`${uid}-help5`} type="number" min="1" max="3650" step="1" required bind:value={() => Number(values['customers.reminderDays'] ?? '30'), (next) => values['customers.reminderDays'] = String(Math.trunc(Number(next) || 0))} /></label><small class="field-help" id={`${uid}-help5`}>{t('settings.reminderDaysHint')}</small></div>
            </div>
          </div>

          <div data-section="stock" hidden={section !== 'stock'} class="section-panel">
            <div class="section-intro"><Package size={26} /><div><h2>{t('settings.tab_stock')}</h2><p>{t('settings.intro_stock')}</p></div></div>
            <ToggleRow label={t('settings.useBarcodes')} help={t('settings.useBarcodesHelp')} bind:checked={flag('products.useBarcodes'), setFlag('products.useBarcodes')} disabled={pending || !editable} />
            <ToggleRow label={t('settings.allowNegativeStock')} help={t('settings.allowNegativeHelp')} bind:checked={flag('stock.allowNegative'), setFlag('stock.allowNegative')} disabled={pending || !editable} />
            <div class="section-card">
              <div class="field"><QtyInput label={t('settings.lowThreshold')} bind:value={() => Number(values['stock.lowThreshold'] ?? '0'), (next) => values['stock.lowThreshold'] = String(next)} min={0} /><small class="field-help">{t('settings.lowThresholdHint')}</small></div>
            </div>
          </div>

          <div data-section="printing" hidden={section !== 'printing'} class="section-panel">
            <div class="section-intro"><Printer size={26} /><div><h2>{t('settings.tab_printing')}</h2><p>{t('settings.intro_printing')}</p></div></div>
            <ToggleRow label={t('printer.direct')} help={t('printer.directHelp')} bind:checked={flag('printing.direct'), setFlag('printing.direct')} disabled={pending || !editable} />
            <div class="section-card">
              <div class="form-grid">
                {#each ['printing.ticketPrinter', 'printing.documentPrinter'] as key}<div class="field-block"><label class="field">{t(key === 'printing.ticketPrinter' ? 'printer.ticketPrinter' : 'printer.documentPrinter')}<select aria-describedby={`${uid}-help6-${key}`} bind:value={values[key]}><option value="">{t('printer.useDefault')}</option>{#each printers as item (item.name)}<option value={item.name}>{item.name}</option>{/each}{#if values[key] && !printers.some(item => item.name === values[key])}<option value={values[key]}>{values[key]}</option>{/if}</select></label><small class="field-help" id={`${uid}-help6-${key}`}>{t(key === 'printing.ticketPrinter' ? 'settings.ticketPrinterHelp' : 'settings.documentPrinterHelp')}</small></div>{/each}
              </div>
              <div class="row"><button type="button" onclick={() => void findPrinters()}><RefreshCw size={17} />{t('printer.refresh')}</button>
                {#if can('templates.edit')}<button type="button" onclick={() => navigate('templates')}><FileText size={17} />{t('settings.openTemplates')}</button>{/if}</div>
            </div>
          </div>

          <div data-section="advanced" hidden={section !== 'advanced'} class="section-panel">
            <div class="section-intro"><Wrench size={26} /><div><h2>{t('settings.tab_advanced')}</h2><p>{t('settings.intro_advanced')}</p></div></div>
            <div class="section-card">
              <h3>{t('settings.wizardTitle')}</h3>
              <p class="field-help">{t(session.noRegisters ? 'settings.wizardHelpNoRegisters' : 'settings.wizardHelp')}</p>
              <div class="row"><button type="button" onclick={() => openWizard()}><Wand2 size={17} />{t('settings.openWizard')}</button></div>
            </div>
            <div class="section-card">
              <h3>{t('settings.numbering')}</h3>
              <p class="field-help">{t('settings.numberingHelp')}</p>
              <div class="form-grid">{#each prefixes as kind}<label class="field">{t(`settings.${kind}Prefix`)}<input bind:value={values[`numbering.${kind}`]} maxlength={24} pattern="[A-Za-z0-9_\-]+" required dir="ltr" /></label>{/each}</div>
            </div>
          </div>
        </fieldset></div>

        {#if editable}
          <div class="save-bar" class:dirty>
            <span class="save-state" role="status">
              {#if error}<CircleAlert size={20} /><span class="error-text">{error}</span>
              {:else if dirty}<CircleAlert size={20} />{t('settings.unsaved')}
              {:else if saved}<CircleCheck size={20} />{t('settings.saved')}
              {:else}<CircleCheck size={20} />{t('settings.upToDate')}{/if}
            </span>
            {#if dirty}<button type="button" disabled={pending} onclick={undo}><Undo2 size={18} />{t('settings.undo')}</button>{/if}
            <button type="submit" class="primary" disabled={pending || !dirty}><Save size={18} />{t(pending ? 'common.saving' : 'settings.save')}</button>
          </div>
        {/if}
      </form>
    </div>

    {#if showDemo && section === 'advanced' && can('products.edit') && can('customers.edit')}
      <section class="demo card" aria-labelledby="demo-title">
        <div class="demo-head"><DatabaseZap size={20} /><h2 id="demo-title">{t('settings.demoData')}</h2><span class="badge warning">{t('settings.devOnly')}</span></div>
        <p class="field-help">{t('settings.demoDataHint')}</p>
        {#if demoError}<p class="alert error" role="alert">{demoError}</p>{/if}{#if demoNotice}<p class="alert success" role="status">{demoNotice}</p>{/if}
        <div class="row">
          {#if can('stock.adjust')}<label class="checkbox"><input type="checkbox" bind:checked={demoStock} disabled={demoPending} />{t('settings.demoStock')}</label>{/if}
          {#if can('documents.create') && can('documents.validate')}<label class="checkbox"><input type="checkbox" bind:checked={demoSales} disabled={demoPending} />{t('settings.demoSales')}</label>{/if}
          {#if can('settings.edit')}<label class="checkbox"><input type="checkbox" bind:checked={demoCompanyFill} disabled={demoPending} />{t('settings.demoCompany')}</label>{/if}
          <span class="spacer"></span>
          <button type="button" class="primary" disabled={demoPending || pending} onclick={() => void seed()}><DatabaseZap size={17} />{t(demoPending ? 'common.loading' : 'settings.loadDemo')}</button>
        </div>
      </section>
    {/if}
  {/if}
</div>

<style>
  fieldset.plain { border: 0; padding: 0; margin: 0; min-width: 0; display: grid; }
  .section-card .row { display: flex; flex-wrap: wrap; gap: .6rem; }
  .section-intro :global(svg) { color: var(--primary); flex-shrink: 0; margin-top: .15rem; }
  .error-text { color: var(--danger); }
  .demo { margin-top: 1.5rem; padding: 1.1rem 1.25rem; display: grid; gap: .75rem; border-style: dashed; }
  .demo-head { display: flex; align-items: center; gap: .6rem; }
  .demo-head h2 { font-size: 1.05rem; }
  .demo .field-help { margin: 0; }
</style>
