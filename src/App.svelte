<script lang="ts">
  import { onMount } from 'svelte';
  import { Store, RefreshCw } from 'lucide-svelte';
  import { execute, isDesktop } from './lib/api';
  import { t, languages, locale, setLanguage } from './lib/i18n.svelte';
  import { errorMessage } from './lib/errors';
  import { session, loadSession } from './lib/session.svelte';
  import { loadSettings, settings, setting } from './lib/settings.svelte';
  import { applyCursor, DEFAULT_CURSOR } from './lib/cursor';
  import { refreshRegister } from './lib/register.svelte';
  import Toast from './lib/ui/Toast.svelte';
  import Setup from './screens/Setup.svelte';
  import Login from './screens/Login.svelte';
  import Shell from './screens/Shell.svelte';
  import PrintPreview from './screens/PrintPreview.svelte';

  let loading = $state(true);
  let needsAdmin = $state(false);
  let error = $state('');
  async function startup() {
    loading = true;
    error = '';
    try {
      const status = await execute<{ needsAdmin: boolean; noLogin?: boolean; noRegisters?: boolean }>('setup_status');
      needsAdmin = status.needsAdmin;
      session.noLogin = status.noLogin === true;
      session.noRegisters = status.noRegisters === true;
      if (!needsAdmin) {
        if (await loadSession()) { await loadSettings(); await refreshRegister(); }
        else if (session.noLogin) error = t('errors.noOwner'); // never fall back to a sign-in screen
      }
    } catch (cause) { error = errorMessage(cause); }
    finally { loading = false; }
  }
  onMount(startup);
  $effect(() => applyCursor(settings.loaded ? { size: setting('cursor.size', DEFAULT_CURSOR.size), color: setting('cursor.color', DEFAULT_CURSOR.color) } : undefined));
</script>

<svelte:head><title>{t('common.appName')}</title></svelte:head>
{#if loading}
  <div class="auth-layout" role="status"><div class="auth-form"><Store size={36}/><h1>{t('common.appName')}</h1><p>{t('common.loading')}</p></div></div>
{:else if error}
  <div class="auth-layout"><div class="auth-form"><Store size={36}/><h1>{t('common.appName')}</h1><p class="alert error" role="alert">{error}</p><button onclick={startup}><RefreshCw size={18}/>{t('common.retry')}</button>{#if !isDesktop}<code>npm run tauri dev</code>{/if}</div></div>
{:else if session.user}
  <Shell/>
  <PrintPreview/>
{:else}
  <div class="auth-layout">
    <div class="auth-form">
      <div class="auth-brand"><Store size={30}/><span>{t('common.appName')}</span></div>
      <label class="field">{t('common.language')}<select value={locale.code} onchange={event => setLanguage(event.currentTarget.value)}>{#each languages as language}<option value={language.code}>{language.name}</option>{/each}</select></label>
      {#if needsAdmin}<Setup oncomplete={startup}/>{:else}<Login/>{/if}
    </div>
  </div>
{/if}
<Toast/>

<style>
  .auth-brand { display:flex; align-items:center; gap:.75rem; font:800 1.8rem var(--font-heading); color:var(--primary); }
</style>