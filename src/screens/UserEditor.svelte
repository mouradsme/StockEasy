<script module lang="ts">
  export interface User { id: number; username: string; displayName: string; roleId: number; active: boolean; language: string }
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { Save, X } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can, session, type Session } from '../lib/session.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import type { Role } from './RoleEditor.svelte';
  let { id = router.params.id ? Number(router.params.id) : null, onsaved = () => navigate('users'), embedded = false, onclose = () => navigate('users') }:
    { id?: number | null; embedded?: boolean; onsaved?: () => void; onclose?: () => void } = $props();
  let username = $state('');
  let displayName = $state('');
  let roleId = $state<number | null>(null);
  let active = $state(true);
  let password = $state('');
  let confirmPassword = $state('');
  let roles = $state<Role[]>([]);
  let loading = $state(true);
  let ready = $state(false);
  let pending = $state(false);
  let saved = $state(false);
  let error = $state('');
  let alive = true;
  async function load() {
    loading = true; error = '';
    try {
      if (!can('users.manage')) throw { code: 'denied', message: 'errors.denied' };
      const [nextRoles, users] = await Promise.all([execute<Role[]>('list_roles'), id === null ? Promise.resolve([]) : execute<User[]>('list_users')]);
      if (!alive) return;
      roles = nextRoles;
      if (id !== null) {
        const user = users.find(row => row.id === id);
        if (!user) throw { code: 'not_found', message: 'errors.notFound' };
        username = user.username; displayName = user.displayName; roleId = user.roleId; active = user.active;
      }
      ready = true;
    } catch (cause) { if (alive) error = errorMessage(cause); } finally { if (alive) loading = false; }
  }
  onMount(() => { void load(); return () => { alive = false; password = ''; confirmPassword = ''; }; });
  async function save(event: SubmitEvent) {
    event.preventDefault(); if (pending || !ready || !can('users.manage')) return;
    if (password !== confirmPassword) { error = t('errors.passwordMismatch'); return; }
    pending = true; error = ''; saved = false;
    try {
      await execute('save_user', { id, username, displayName, roleId, active, password: password || null });
      saved = true; password = ''; confirmPassword = '';
      session.user = await execute<Session | null>('session'); onsaved();
    } catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<section>
  {#if !embedded}<header class="page-header"><h2>{t(id === null ? 'users.new' : 'users.edit')}</h2><button class="icon-button" title={t('common.close')} aria-label={t('common.close')} disabled={pending} onclick={onclose}><X size={18} /></button></header>{/if}
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if saved}<p class="alert success" role="status">{t('common.saved')}</p>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>{:else if !ready}<button onclick={() => void load()}>{t('common.retry')}</button>{:else}
    <form onsubmit={save}><fieldset disabled={pending || !can('users.manage')}><div class="form-grid">
      <label class="field">{t('users.username')}<input bind:value={username} required maxlength={100} autocomplete="off" /></label>
      <label class="field">{t('users.displayName')}<input bind:value={displayName} required maxlength={200} autocomplete="off" /></label>
      <label class="field">{t('users.role')}<select bind:value={roleId} required><option value={null} disabled>{t('common.select')}</option>{#each roles as role}<option value={role.id}>{role.name}</option>{/each}</select></label>
      <label class="checkbox"><input type="checkbox" bind:checked={active} />{t('users.active')}</label>
      <label class="field">{t(id === null ? 'users.password' : 'users.newPassword')}<input type="password" bind:value={password} required={id === null} minlength={8} maxlength={1024} autocomplete="new-password" />{#if id !== null}<span class="field-help">{t('users.keepPassword')}</span>{/if}</label>
      <label class="field">{t('users.confirmPassword')}<input type="password" bind:value={confirmPassword} required={id === null || password.length > 0} minlength={8} maxlength={1024} autocomplete="new-password" aria-invalid={confirmPassword.length > 0 && password !== confirmPassword} /></label>
    </div></fieldset><footer class="dialog-footer"><button type="button" disabled={pending} onclick={onclose}>{t('common.cancel')}</button>{#if can('users.manage')}<button type="submit" disabled={pending || saved || roleId === null}><Save size={16} />{t(pending ? 'common.saving' : 'common.save')}</button>{/if}</footer></form>
  {/if}
</section>