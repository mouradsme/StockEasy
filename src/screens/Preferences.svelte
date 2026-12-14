<script lang="ts">
  import { onMount } from 'svelte';
  import { Save, KeyRound, Sun, Moon, Palette, TreeDeciduous } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t, languages, locale, setLanguage } from '../lib/i18n.svelte';
  import { session, type Session } from '../lib/session.svelte';
  import { themes, theme, setTheme } from '../lib/themes.svelte';
  import { textSizes, textSize, setTextSize } from '../lib/textSize.svelte';
  let language = $state('');
  let current = $state('');
  let next = $state('');
  let confirmation = $state('');
  let loading = $state(true);
  let ready = $state(false);
  let pending = $state(false);
  let error = $state('');
  let notice = $state('');
  let alive = true;
  async function load() {
    loading = true; error = '';
    try {
      const user = await execute<Session | null>('session');
      if (!alive) return;
      if (!user) throw { code: 'unauthenticated', message: 'errors.unauthenticated' };
      session.user = user; language = user.language; ready = true;
    } catch (cause) { if (alive) error = errorMessage(cause); } finally { if (alive) loading = false; }
  }
  onMount(() => { void load(); return () => { alive = false; current = ''; next = ''; confirmation = ''; }; });
  async function saveLanguage(event: SubmitEvent) {
    event.preventDefault(); if (pending || !ready) return;
    pending = true; error = ''; notice = '';
    try {
      await execute('set_own_language', { language });
      if (session.user) session.user.language = language;
      setLanguage(language); notice = 'common.saved';
    } catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
  async function changePassword(event: SubmitEvent) {
    event.preventDefault(); if (pending || !ready) return;
    error = ''; notice = '';
    if (next !== confirmation) { error = t('errors.passwordMismatch'); return; }
    pending = true;
    try { await execute('change_own_password', { current, next }); current = ''; next = ''; confirmation = ''; notice = 'users.passwordChanged'; }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<div class="page">
  <header class="page-header"><h1>{t('settings.preferences')}</h1></header>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if notice}<p class="alert success" role="status">{t(notice)}</p>{/if}
  <fieldset disabled={pending}><legend>{t('settings.appearance')}</legend><div class="theme-options">{#each themes as item}<label class="theme-option" class:selected={theme.id === item.id}><input type="radio" name="theme" value={item.id} checked={theme.id === item.id} onchange={() => setTheme(item.id)} />{#if item.id === 'clair'}<Sun size={20} />{:else if item.id === 'nuit'}<Moon size={20} />{:else if item.id === 'bois'}<TreeDeciduous size={20} />{:else}<Palette size={20} />{/if}<span>{item.id === 'clair' ? t('settings.themeLight') : item.id === 'nuit' ? t('settings.themeDark') : item.id === 'bois' ? t('settings.themeWood') : item.name}</span></label>{/each}</div></fieldset>
  <fieldset><legend>{t('settings.textSize')}</legend><p class="field-help">{t('settings.textSizeHelp')}</p><div class="theme-options">{#each textSizes as size}<label class="theme-option size-option" class:selected={textSize.value === size}><input type="radio" name="text-size" value={size} checked={textSize.value === size} onchange={() => setTextSize(size)} /><span class="sample sample-{size}" aria-hidden="true">Aa</span>{t(`settings.textSize_${size}`)}</label>{/each}</div></fieldset>
  {#if loading}<p role="status">{t('common.loading')}</p>{:else if !ready}<button onclick={() => void load()}>{t('common.retry')}</button>{:else}
    <form onsubmit={saveLanguage}><fieldset disabled={pending}><legend>{t('settings.language')}</legend><div class="toolbar"><label class="field search">{t('common.language')}<select bind:value={language}>{#each languages as item}<option value={item.code}>{item.name}</option>{/each}</select></label><button type="submit" disabled={language === session.user?.language && language === locale.code}><Save size={16} />{t('common.save')}</button></div></fieldset></form>
    <form onsubmit={changePassword}><fieldset disabled={pending}><legend>{t('settings.account')}</legend><div class="form-grid">
      <label class="field">{t('users.username')}<input readonly value={session.user?.username ?? ''} autocomplete="username" /></label>
      <label class="field">{t('users.currentPassword')}<input type="password" bind:value={current} required maxlength={1024} autocomplete="current-password" /></label>
      <label class="field">{t('users.newPassword')}<input type="password" bind:value={next} required minlength={8} maxlength={1024} autocomplete="new-password" /></label>
      <label class="field">{t('users.confirmPassword')}<input type="password" bind:value={confirmation} required minlength={8} maxlength={1024} autocomplete="new-password" aria-invalid={confirmation.length > 0 && next !== confirmation} /></label>
    </div><footer class="dialog-footer"><button type="submit"><KeyRound size={16} />{t(pending ? 'common.saving' : 'users.changePassword')}</button></footer></fieldset></form>
  {/if}
</div>

<style>
  .theme-options { display: flex; flex-wrap: wrap; gap: .75rem; }
  .theme-option { display: flex; align-items: center; gap: .65rem; padding: .8rem 1rem; border: 1px solid var(--border); border-radius: var(--radius); cursor: pointer; background: var(--surface); }
  .theme-option.selected { border-color: var(--primary); background: var(--primary-soft); color: var(--primary); }
  .sample { font-family: var(--font-heading); font-weight: 800; line-height: 1; }
  .sample-normal { font-size: 14px; } .sample-large { font-size: 18px; } .sample-xlarge { font-size: 23px; }
</style>