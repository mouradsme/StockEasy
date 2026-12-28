<script lang="ts">
  import { UserPlus, KeyRound, DoorOpen, ArrowLeft } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { t, locale } from '../lib/i18n.svelte';
  import { errorMessage } from '../lib/errors';
  import { session } from '../lib/session.svelte';
  let { oncomplete }: { oncomplete: () => Promise<void> } = $props();
  /**
   * First start. The owner chooses between accounts with passwords (several people, each signing in) and no
   * sign-in at all (the app opens straight into the owner's account). Sign-in can be turned on later in Users.
   */
  let mode = $state<'accounts' | 'open' | null>(session.noLogin ? 'open' : null); // no choice without sign-in
  let username = $state('');
  let displayName = $state('');
  let password = $state('');
  let confirmation = $state('');
  let busy = $state(false);
  let error = $state('');
  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy || !mode) return;
    const requireLogin = mode === 'accounts';
    if (requireLogin && password !== confirmation) { error = t('errors.passwordMismatch'); return; }
    busy = true; error = '';
    try {
      await execute('create_first_admin', {
        username: requireLogin ? username : 'admin', displayName, password: requireLogin ? password : '', requireLogin,
        language: locale.code, adminRole: t('setup.adminRole'), cashierRole: t('setup.cashierRole'),
        priceLevels: [t('setup.retail'), t('setup.wholesale')], registerName: t('setup.registerName'),
      });
      password = ''; confirmation = '';
      await oncomplete();
    } catch (cause) { error = errorMessage(cause); }
    finally { busy = false; }
  }
</script>

{#if mode === null}
  <h1>{t('setup.howTitle')}</h1>
  <p class="field-help">{t('setup.howIntro')}</p>
  <div class="modes">
    <button type="button" class="mode" onclick={() => mode = 'open'}><DoorOpen size={26} /><span><strong>{t('setup.openMode')}</strong><small>{t('setup.openModeHint')}</small></span></button>
    <button type="button" class="mode" onclick={() => mode = 'accounts'}><KeyRound size={26} /><span><strong>{t('setup.accountsMode')}</strong><small>{t('setup.accountsModeHint')}</small></span></button>
  </div>
{:else}
  <h1>{t(session.noLogin ? 'setup.ownerTitle' : mode === 'accounts' ? 'setup.administrator' : 'setup.openMode')}</h1>
  <form onsubmit={submit} class="auth-form">
    {#if mode === 'accounts'}<label class="field">{t('setup.username')}<input bind:value={username} required maxlength="80" autocomplete="username"/></label>{/if}
    <label class="field">{t(mode === 'accounts' ? 'setup.displayName' : 'setup.ownerName')}<input bind:value={displayName} required maxlength="160" autocomplete="name"/></label>
    {#if mode === 'accounts'}
      <label class="field">{t('setup.password')}<input type="password" bind:value={password} required minlength="10" autocomplete="new-password"/></label>
      <label class="field">{t('setup.confirmPassword')}<input type="password" bind:value={confirmation} required minlength="10" autocomplete="new-password"/></label>
    {:else if !session.noLogin}<p class="field-help">{t('setup.openModeLater')}</p>{/if}
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}
    <button type="submit" disabled={busy}><UserPlus size={18}/>{t(busy ? 'common.saving' : 'setup.submit')}</button>
    {#if !session.noLogin}<button type="button" class="ghost" disabled={busy} onclick={() => { mode = null; error = ''; }}><ArrowLeft size={18} class="flip"/>{t('common.back')}</button>{/if}
  </form>
{/if}

<style>
  .modes { display: flex; flex-direction: column; gap: .75rem; }
  .mode { display: flex; align-items: center; gap: .9rem; justify-content: flex-start; text-align: start; padding: 1rem; min-height: 5rem; }
  .mode span { display: flex; flex-direction: column; gap: .2rem; }
  .mode small { color: var(--muted); font-weight: 400; }
</style>
