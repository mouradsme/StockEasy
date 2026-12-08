<script lang="ts">
  import { LogIn } from 'lucide-svelte';
  import { login } from '../lib/session.svelte';
  import { t } from '../lib/i18n.svelte';
  import { errorMessage } from '../lib/errors';
  let username = $state('');
  let password = $state('');
  let busy = $state(false);
  let error = $state('');
  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true; error = '';
    try {
      await login(username, password);
      password = '';
    } catch (cause) { error = errorMessage(cause); }
    finally { busy = false; }
  }
</script>

<h1>{t('login.title')}</h1>
<form onsubmit={submit} class="auth-form">
  <label class="field">{t('users.username')}<input bind:value={username} required autocomplete="username"/></label>
  <label class="field">{t('users.password')}<input bind:value={password} type="password" required autocomplete="current-password"/></label>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  <button type="submit" disabled={busy}><LogIn size={18}/>{t(busy ? 'common.loading' : 'login.submit')}</button>
</form>