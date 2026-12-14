<script lang="ts">
  import { onMount } from 'svelte';
  import { Save, RefreshCw, DatabaseZap } from 'lucide-svelte';
  import { loadDemoData, loadDemoSales, demoCompany } from '../lib/demo';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { saveSettings } from '../lib/settings.svelte';
  import { refreshRegister } from '../lib/register.svelte';
  import { listPrinters, type Printer } from '../lib/printPreview.svelte';
  import QtyInput from '../lib/ui/QtyInput.svelte';
  import MoneyInput from '../lib/ui/MoneyInput.svelte';
  let values = $state<Record<string, string>>({});
  let loading = $state(true);
  let ready = $state(false);
  let pending = $state(false);
  let saved = $state(false);
  let error = $state('');
  let generation = 0;
  let printers = $state<Printer[]>([]);
  async function findPrinters() { try { printers = await listPrinters(); } catch { printers = []; } }
  const prefixes = ['ticket', 'delivery', 'invoice', 'credit', 'receipt'];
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
        if (Object.keys(missing).length) { await saveSettings({ ...current, ...missing }); values = { ...current, ...missing }; }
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
    try { const result = await execute<Record<string, string>>('get_settings'); if (request === generation) { values = result; ready = true; } }
    catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); void findPrinters(); return () => { generation++; }; });
  async function save(event: SubmitEvent) {
    event.preventDefault(); if (pending || !ready || !can('settings.edit')) return;
    pending = true; saved = false; error = '';
    try { await saveSettings({ ...values }); await refreshRegister().catch(() => {}); saved = true; }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<div class="page">
  <header class="page-header"><h1>{t('settings.title')}</h1><button class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading || pending} onclick={() => void load()}><RefreshCw size={18} /></button></header>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if saved}<p class="alert success" role="status">{t('settings.saved')}</p>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>{:else if !ready}<button onclick={() => void load()}>{t('common.retry')}</button>{:else}
    <form onsubmit={save} oninput={() => saved = false}>
      <fieldset disabled={pending || !can('settings.edit')}><legend>{t('settings.company')}</legend><div class="form-grid">
        <label class="field full">{t('settings.companyName')}<input bind:value={values['company.name']} maxlength={10000} autocomplete="organization" /></label>
        <label class="field full">{t('settings.address')}<textarea bind:value={values['company.address']} maxlength={10000} autocomplete="street-address"></textarea></label>
        <label class="field">{t('settings.phone')}<input type="tel" bind:value={values['company.phone']} maxlength={10000} autocomplete="tel" /></label>
        <label class="field">{t('settings.email')}<input type="email" bind:value={values['company.email']} maxlength={10000} autocomplete="email" /></label>
      </div></fieldset>
      <fieldset disabled={pending || !can('settings.edit')}><legend>{t('settings.legal')}</legend><div class="form-grid">{#each ['nif', 'nis', 'rc', 'ai'] as field}<label class="field">{t(`settings.${field}`)}<input bind:value={values[`company.${field}`]} maxlength={10000} /></label>{/each}</div></fieldset>
      <fieldset disabled={pending || !can('settings.edit')}><legend>{t('settings.currency')}</legend><div class="form-grid">
        <label class="field">{t('settings.currencyCode')}<input bind:value={values['currency.code']} maxlength={16} required /></label>
        <label class="field">{t('settings.currencySymbol')}<input bind:value={values['currency.symbol']} maxlength={16} required /></label>
        <label class="field">{t('settings.decimals')}<select bind:value={values['currency.decimals']}>{#each ['0', '1', '2', '3', '4'] as decimals}<option value={decimals}>{decimals}</option>{/each}</select></label>
      </div></fieldset>
      <fieldset disabled={pending || !can('settings.edit')}><legend>{t('settings.numbering')}</legend><div class="form-grid">{#each prefixes as kind}<label class="field">{t(`settings.${kind}Prefix`)}<input bind:value={values[`numbering.${kind}`]} maxlength={24} pattern="[A-Za-z0-9_\-]+" required dir="ltr" /></label>{/each}</div></fieldset>
      <fieldset disabled={pending || !can('settings.edit')}><legend>{t('settings.stock')}</legend><div class="form-grid">
        <div class="field"><QtyInput label={t('settings.lowThreshold')} bind:value={() => Number(values['stock.lowThreshold'] ?? '0'), (next) => values['stock.lowThreshold'] = String(next)} min={0} /><small class="field-help">{t('settings.lowThresholdHint')}</small></div>
        <label class="checkbox"><input type="checkbox" checked={values['stock.allowNegative'] === '1'} onchange={(event) => values['stock.allowNegative'] = event.currentTarget.checked ? '1' : '0'} />{t('settings.allowNegativeStock')}</label>
        <label class="checkbox"><input type="checkbox" checked={values['products.useBarcodes'] === '1'} onchange={(event) => values['products.useBarcodes'] = event.currentTarget.checked ? '1' : '0'} /><span>{t('settings.useBarcodes')}<small class="field-help">{t('settings.useBarcodesHelp')}</small></span></label>
        <div class="field"><MoneyInput label={t('settings.defaultTax')} bind:value={() => Number(values['products.defaultTax'] ?? '0'), (next) => values['products.defaultTax'] = String(next)} min={0} max={10000} /><small class="field-help">{t('settings.defaultTaxHint')}</small></div>
      </div></fieldset>
      <fieldset disabled={pending || !can('settings.edit')}><legend>{t('settings.customers')}</legend><div class="form-grid">
        <label class="field">{t('settings.reminderDays')}<input type="number" min="1" max="3650" step="1" required bind:value={() => Number(values['customers.reminderDays'] ?? '30'), (next) => values['customers.reminderDays'] = String(Math.trunc(Number(next) || 0))} /><small class="field-help">{t('settings.reminderDaysHint')}</small></label>
      </div></fieldset>
      <fieldset disabled={pending || !can('settings.edit')}><legend>{t('settings.pos')}</legend><label class="checkbox"><input type="checkbox" checked={values['pos.autoPrint'] === '1'} onchange={(event) => values['pos.autoPrint'] = event.currentTarget.checked ? '1' : '0'} />{t('settings.autoPrintTicket')}</label></fieldset>
      <fieldset disabled={pending || !can('settings.edit')}><legend>{t('printer.settingsTitle')}</legend>
        <label class="checkbox"><input type="checkbox" checked={values['printing.direct'] === '1'} onchange={(event) => values['printing.direct'] = event.currentTarget.checked ? '1' : '0'} />{t('printer.direct')}</label>
        <p class="field-help">{t('printer.directHelp')}</p>
        <div class="form-grid">
          {#each ['printing.ticketPrinter', 'printing.documentPrinter'] as key}<label class="field">{t(key === 'printing.ticketPrinter' ? 'printer.ticketPrinter' : 'printer.documentPrinter')}<select bind:value={values[key]}><option value="">{t('printer.useDefault')}</option>{#each printers as item (item.name)}<option value={item.name}>{item.name}</option>{/each}{#if values[key] && !printers.some(item => item.name === values[key])}<option value={values[key]}>{values[key]}</option>{/if}</select></label>{/each}
        </div>
        <button type="button" onclick={() => void findPrinters()}><RefreshCw size={17} />{t('printer.refresh')}</button>
      </fieldset>
      <fieldset disabled={pending || !can('settings.edit')}><legend>{t('settings.registers')}</legend><label class="checkbox"><input type="checkbox" checked={values['registers.auto'] === '1'} onchange={(event) => values['registers.auto'] = event.currentTarget.checked ? '1' : '0'} />{t('settings.autoRegister')}</label><p class="field-help">{t('settings.autoRegisterHelp')}</p><label class="checkbox"><input type="checkbox" checked={values['registers.blindClose'] === '1'} onchange={(event) => values['registers.blindClose'] = event.currentTarget.checked ? '1' : '0'} />{t('settings.blindClose')}</label></fieldset>
      {#if can('settings.edit')}<footer class="dialog-footer"><button type="submit" disabled={pending}><Save size={18} />{t(pending ? 'common.saving' : 'settings.save')}</button></footer>{/if}
    </form>
    {#if showDemo && can('products.edit') && can('customers.edit')}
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
  .demo { margin-top: 1.5rem; padding: 1.1rem 1.25rem; display: grid; gap: .75rem; border-style: dashed; }
  .demo-head { display: flex; align-items: center; gap: .6rem; }
  .demo-head h2 { font-size: 1.05rem; }
  .demo .field-help { margin: 0; }
</style>
