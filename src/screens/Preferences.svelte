<script lang="ts">
  import { onMount } from 'svelte';
  import { KeyRound, Palette, Languages, UserRound, Eye, EyeOff, CircleCheck } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { session, type Session } from '../lib/session.svelte';
  import LookChoices from './parts/LookChoices.svelte';
  import LanguageChoice from './parts/LanguageChoice.svelte';

  const uid = $props.id();
  let current = $state('');
  let next = $state('');
  let confirmation = $state('');
  let reveal = $state(false);
  let pending = $state(false);
  let error = $state('');
  let notice = $state('');
  let alive = true;
  const mismatch = $derived(confirmation.length > 0 && next !== confirmation);
  onMount(() => {
    void execute<Session | null>('session').then(user => { if (alive && user) session.user = user; }).catch(() => {});
    return () => { alive = false; current = ''; next = ''; confirmation = ''; };
  });
  async function changePassword(event: SubmitEvent) {
    event.preventDefault(); if (pending) return;
    error = ''; notice = '';
    if (next !== confirmation) { error = t('errors.passwordMismatch'); return; }
    pending = true;
    try { await execute('change_own_password', { current, next }); current = ''; next = ''; confirmation = ''; notice = t('users.passwordChanged'); }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<div class="section-panel">
  <p class="field-help page-lead">{t('settings.preferencesLead')}</p>
      {#if error}<p class="alert error" role="alert">{error}</p>{/if}
        <div class="section-intro"><Palette size={26} /><div><h2>{t('settings.pref_look')}</h2><p>{t('settings.prefIntro_look')}</p></div></div>
        <section class="section-card" aria-labelledby={`${uid}-theme`}><h3 id={`${uid}-theme`}>{t('settings.theme')}</h3><LookChoices part="theme" /></section>
        <section class="section-card" aria-labelledby={`${uid}-size`}><h3 id={`${uid}-size`}>{t('settings.textSize')}</h3><p class="field-help">{t('settings.textSizeHelp')}</p><LookChoices part="size" /></section>
                <div class="section-intro"><Languages size={26} /><div><h2>{t('settings.pref_language')}</h2><p>{t('settings.prefIntro_language')}</p></div></div>
        <section class="section-card"><LanguageChoice onerror={(message) => error = message} /></section>
        <p class="applied"><CircleCheck size={18} />{t('settings.appliedAtOnce')}</p>
      {#if !session.noLogin}
        <div class="section-intro"><UserRound size={26} /><div><h2>{t('settings.pref_account')}</h2><p>{t('settings.prefIntro_account')}</p></div></div>
        <section class="section-card who">
          <span class="avatar-big" aria-hidden="true">{(session.user?.displayName || session.user?.username || '?').slice(0, 1).toLocaleUpperCase()}</span>
          <div><strong>{session.user?.displayName}</strong><span class="field-help">{t('users.username')} : <span dir="ltr">{session.user?.username}</span></span></div>
        </section>
        <form class="section-card" onsubmit={changePassword}>
          <h3>{t('users.changePassword')}</h3>
          <p class="field-help">{t('settings.passwordHelp')}</p>
          <fieldset class="plain" disabled={pending}>
            <input type="text" class="visually-hidden" tabindex="-1" aria-hidden="true" readonly value={session.user?.username ?? ''} autocomplete="username" />
            <div class="form-grid">
              <label class="field full">{t('users.currentPassword')}<input type={reveal ? 'text' : 'password'} bind:value={current} required maxlength={1024} autocomplete="current-password" /></label>
              <label class="field">{t('users.newPassword')}<input type={reveal ? 'text' : 'password'} bind:value={next} required minlength={8} maxlength={1024} autocomplete="new-password" /><small class="field-help">{t('settings.passwordRule')}</small></label>
              <label class="field">{t('users.confirmPassword')}<input type={reveal ? 'text' : 'password'} bind:value={confirmation} required minlength={8} maxlength={1024} autocomplete="new-password" aria-invalid={mismatch} />{#if mismatch}<small class="field-error">{t('errors.passwordMismatch')}</small>{/if}</label>
            </div>
            <div class="row">
              <button type="button" onclick={() => reveal = !reveal}>{#if reveal}<EyeOff size={17} />{t('login.hidePassword')}{:else}<Eye size={17} />{t('login.showPassword')}{/if}</button>
              <span class="spacer"></span>
              <button type="submit" class="primary"><KeyRound size={17} />{t(pending ? 'common.saving' : 'users.changePassword')}</button>
            </div>
          </fieldset>
          {#if notice}<p class="alert success" role="status">{notice}</p>{/if}
        </form>
      {/if}
</div>

<style>
  .page-lead { margin: 0; font-size: 1rem; }
  fieldset.plain { border: 0; padding: 0; margin: 0; min-width: 0; display: grid; gap: 1rem; }
  .row { display: flex; flex-wrap: wrap; gap: .6rem; align-items: center; }
  .section-intro :global(svg) { color: var(--primary); flex-shrink: 0; margin-top: .15rem; }
  .applied { display: flex; align-items: center; gap: .5rem; margin: 0; color: var(--success); font-weight: 600; }
  .who { display: flex; align-items: center; gap: 1rem; }
  .who div { display: grid; gap: .2rem; }
  .who strong { font-size: 1.15rem; }
  .avatar-big { display: grid; place-items: center; width: 3.4rem; height: 3.4rem; border-radius: 50%; background: var(--primary); color: var(--surface); font: 800 1.4rem var(--font-heading); flex-shrink: 0; }
  .field-error { color: var(--danger); font-weight: 600; font-size: .88rem; }
</style>
