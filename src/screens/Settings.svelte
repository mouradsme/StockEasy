<script lang="ts">
  import { onMount } from 'svelte';
  import { Save, RefreshCw } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { saveSettings } from '../lib/settings.svelte';
  let values = $state<Record<string, string>>({});
  let loading = $state(true);
  let ready = $state(false);
  let pending = $state(false);
  let saved = $state(false);
  let error = $state('');
  let generation = 0;
  const prefixes = ['ticket', 'delivery', 'invoice', 'credit', 'receipt'];
  async function load() {
    const request = ++generation; loading = true; error = ''; saved = false;
    try { const result = await execute<Record<string, string>>('get_settings'); if (request === generation) { values = result; ready = true; } }
    catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });
  async function save(event: SubmitEvent) {
    event.preventDefault(); if (pending || !ready || !can('settings.edit')) return;
    pending = true; saved = false; error = '';
    try { await saveSettings({ ...values }); saved = true; }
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
      <fieldset disabled={pending || !can('settings.edit')}><legend>{t('settings.stock')}</legend><label class="checkbox"><input type="checkbox" checked={values['stock.allowNegative'] === '1'} onchange={(event) => values['stock.allowNegative'] = event.currentTarget.checked ? '1' : '0'} />{t('settings.allowNegativeStock')}</label></fieldset>
      <fieldset disabled={pending || !can('settings.edit')}><legend>{t('settings.registers')}</legend><label class="checkbox"><input type="checkbox" checked={values['registers.blindClose'] === '1'} onchange={(event) => values['registers.blindClose'] = event.currentTarget.checked ? '1' : '0'} />{t('settings.blindClose')}</label></fieldset>
      {#if can('settings.edit')}<footer class="dialog-footer"><button type="submit" disabled={pending}><Save size={18} />{t(pending ? 'common.saving' : 'settings.save')}</button></footer>{/if}
    </form>
  {/if}
</div>