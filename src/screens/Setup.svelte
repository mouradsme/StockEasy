<script lang="ts">
  import { UserPlus } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { t, locale } from '../lib/i18n.svelte';
  import { errorMessage } from '../lib/errors';
  let { oncomplete }: { oncomplete: () => Promise<void> } = $props();
  let username = $state('');
  let displayName = $state('');
  let password = $state('');
  let confirmation = $state('');
  let busy = $state(false);
  let error = $state('');
  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    if (password !== confirmation) { error = t('errors.passwordMismatch'); return; }
    busy = true; error = '';
    try {
      await execute('create_first_admin', { username, displayName, password, language:locale.code, adminRole:t('setup.adminRole'), cashierRole:t('setup.cashierRole'), priceLevels:[t('setup.retail'),t('setup.wholesale')], registerName:t('setup.registerName') });
      password = ''; confirmation = '';
      await oncomplete();
    } catch (cause) { error = errorMessage(cause); }
    finally { busy = false; }
  }
</script>

<h1>{t('setup.administrator')}</h1>
<form onsubmit={submit} class="auth-form">
  <label class="field">{t('setup.username')}<input bind:value={username} required maxlength="80" autocomplete="username"/></label>
  <label class="field">{t('setup.displayName')}<input bind:value={displayName} required maxlength="160" autocomplete="name"/></label>
  <label class="field">{t('setup.password')}<input type="password" bind:value={password} required minlength="10" autocomplete="new-password"/></label>
  <label class="field">{t('setup.confirmPassword')}<input type="password" bind:value={confirmation} required minlength="10" autocomplete="new-password"/></label>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  <button type="submit" disabled={busy}><UserPlus size={18}/>{t(busy ? 'common.saving' : 'setup.submit')}</button>
</form>