<script module lang="ts">
  export interface Role { id: number; name: string; isAdmin: boolean; permissions: string[] }
  export const permissionNames = [
    'pos.sell', 'pos.on_account', 'pos.discount', 'pos.price_override', 'pos.refund', 'products.view', 'products.edit', 'products.delete',
    'prices.edit', 'customers.edit', 'customers.debts', 'dashboard.view', 'stock.view', 'stock.adjust', 'stock.receive', 'supply.view', 'supply.edit', 'supply.pay', 'documents.view', 'documents.create',
    'documents.validate', 'documents.cancel', 'journal.view', 'journal.activity', 'registers.operate', 'registers.manage',
    'templates.edit', 'users.manage', 'settings.edit'
  ];
</script>

<script lang="ts">
  import { onMount } from 'svelte';
  import { Save, X, CheckCheck, Square } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can, session, type Session } from '../lib/session.svelte';
  import { navigate, router } from '../lib/router.svelte';
  let { id = router.params.id ? Number(router.params.id) : null, onsaved = () => navigate('users'), embedded = false, onclose = () => navigate('users') }:
    { id?: number | null; embedded?: boolean; onsaved?: () => void; onclose?: () => void } = $props();
  let name = $state('');
  let permissions = $state<string[]>([]);
  let isAdmin = $state(false);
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
      const roles = await execute<Role[]>('list_roles');
      if (!alive) return;
      if (id !== null) {
        const role = roles.find(row => row.id === id);
        if (!role) throw { code: 'not_found', message: 'errors.notFound' };
        name = role.name; permissions = role.permissions; isAdmin = role.isAdmin;
      }
      ready = true;
    } catch (cause) { if (alive) error = errorMessage(cause); } finally { if (alive) loading = false; }
  }
  onMount(() => { void load(); return () => { alive = false; }; });
  async function save(event: SubmitEvent) {
    event.preventDefault(); if (pending || !ready || !can('users.manage')) return;
    pending = true; error = ''; saved = false;
    try {
      await execute('save_role', { id, name, permissions }); saved = true;
      session.user = await execute<Session | null>('session'); onsaved();
    } catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<section>
  {#if !embedded}<header class="page-header"><h2>{t(id === null ? 'users.newRole' : 'users.editRole')}</h2><button class="icon-button" title={t('common.close')} aria-label={t('common.close')} disabled={pending} onclick={onclose}><X size={18} /></button></header>{/if}
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if saved}<p class="alert success" role="status">{t('common.saved')}</p>{/if}
  {#if loading}<p role="status">{t('common.loading')}</p>{:else if !ready}<button onclick={() => void load()}>{t('common.retry')}</button>{:else}
    <form onsubmit={save}>
      <fieldset disabled={pending || !can('users.manage')}><label class="field">{t('common.name')}<input bind:value={name} required maxlength={100} /></label></fieldset>
      <fieldset disabled={pending || isAdmin || !can('users.manage')}><legend>{t('users.permissions')}</legend>
        {#if isAdmin}<p class="badge success">{t('users.administrator')} · {t('users.allPermissions')}</p>{:else}<div class="toolbar"><button type="button" onclick={() => permissions = [...permissionNames]}><CheckCheck size={16} />{t('users.selectAll')}</button><button type="button" onclick={() => permissions = []}><Square size={16} />{t('users.clearAll')}</button></div>{/if}
        <div class="form-grid">{#each permissionNames.filter(name => !session.noRegisters || !name.startsWith('registers.')) as permission}<label class="checkbox"><input type="checkbox" checked={isAdmin || permissions.includes(permission)} onchange={(event) => permissions = event.currentTarget.checked ? [...permissions, permission] : permissions.filter(value => value !== permission)} />{t(`permissions.${permission}`)}</label>{/each}</div>
      </fieldset>
      <footer class="dialog-footer"><button type="button" disabled={pending} onclick={onclose}>{t('common.cancel')}</button>{#if can('users.manage')}<button type="submit" disabled={pending || saved}><Save size={16} />{t(pending ? 'common.saving' : 'common.save')}</button>{/if}</footer>
    </form>
  {/if}
</section>