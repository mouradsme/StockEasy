<script lang="ts">
  import { KeyRound } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { errorMessage } from '../../lib/errors';
  import { t } from '../../lib/i18n.svelte';
  import { loadSettings, setting } from '../../lib/settings.svelte';
  import ToggleRow from '../../lib/ui/ToggleRow.svelte';

  /**
   * Turns sign-in on or off. Off: the app opens straight into the current account (one-person shops).
   * On: everyone signs in; the current account needs a password first.
   */
  const uid = $props.id();
  let asking = $state(false);
  let password = $state('');
  let confirmation = $state('');
  let pending = $state(false);
  let error = $state('');
  let notice = $state('');
  const required = $derived(setting('auth.required', '1') !== '0');

  async function apply(next: boolean, newPassword: string | null = null) {
    pending = true; error = ''; notice = '';
    try {
      await execute('set_login_required', { required: next, password: newPassword });
      await loadSettings();
      asking = false; password = ''; confirmation = '';
      notice = next ? 'users.signInOn' : 'users.signInOff';
    } catch (cause) {
      // An account without a password must choose one before sign-in can be required.
      if (next && newPassword === null) asking = true; else error = errorMessage(cause);
    } finally { pending = false; }
  }
  function toggle(next: boolean) {
    if (pending) return;
    if (!next && !window.confirm(t('users.signInOffConfirm'))) return;
    void apply(next);
  }
  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (password !== confirmation) { error = t('errors.passwordMismatch'); return; }
    void apply(true, password);
  }
</script>

<section class="section sign-in" aria-labelledby={`${uid}-title`}>
  <h2 id={`${uid}-title`}><KeyRound size={18} /> {t('users.signIn')}</h2>
  <ToggleRow label={t('users.requireSignIn')} help={t('users.requireSignInHelp')} bind:checked={() => required, toggle} />
  {#if asking}
    <form onsubmit={submit} class="form-grid">
      <p class="field-help full">{t('users.signInPasswordNeeded')}</p>
      <label class="field">{t('setup.password')}<input type="password" bind:value={password} required minlength="8" autocomplete="new-password" /></label>
      <label class="field">{t('setup.confirmPassword')}<input type="password" bind:value={confirmation} required minlength="8" autocomplete="new-password" /></label>
      <div class="toolbar full"><button type="submit" class="primary" disabled={pending}>{t('users.requireSignIn')}</button><button type="button" disabled={pending} onclick={() => { asking = false; password = ''; confirmation = ''; }}>{t('common.cancel')}</button></div>
    </form>
  {/if}
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if notice}<p class="alert success" role="status">{t(notice)}</p>{/if}
</section>

<style>
  .sign-in h2 { display: flex; align-items: center; gap: .4rem; }
</style>
