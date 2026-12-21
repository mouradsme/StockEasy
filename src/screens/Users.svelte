<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus, Pencil, Trash2, RefreshCw, ChevronLeft, ChevronRight, ShieldCheck } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t, languages } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import Dialog from '../lib/ui/Dialog.svelte';
  import UserEditor, { type User } from './UserEditor.svelte';
  import RoleEditor, { type Role } from './RoleEditor.svelte';
  import SignInMode from './parts/SignInMode.svelte';
  let users = $state<User[]>([]);
  let roles = $state<Role[]>([]);
  let tab = $state<'users' | 'roles'>('users');
  let query = $state('');
  let page = $state(0);
  let loading = $state(true);
  let pending = $state(false);
  let editing = $state(false);
  let selected = $state<number | null>(null);
  let error = $state('');
  let notice = $state('');
  let generation = 0;
  const filteredUsers = $derived(users.filter(user => `${user.username} ${user.displayName}`.toLocaleLowerCase().includes(query.toLocaleLowerCase())));
  const filteredRoles = $derived(roles.filter(role => role.name.toLocaleLowerCase().includes(query.toLocaleLowerCase())));
  const count = $derived(tab === 'users' ? filteredUsers.length : filteredRoles.length);
  async function load() {
    const request = ++generation; loading = true; error = '';
    try {
      if (!can('users.manage')) throw { code: 'denied', message: 'errors.denied' };
      const [nextUsers, nextRoles] = await Promise.all([execute<User[]>('list_users'), execute<Role[]>('list_roles')]);
      if (request !== generation) return;
      users = nextUsers; roles = nextRoles; page = 0;
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });
  function edit(id: number | null) { selected = id; editing = true; notice = ''; }
  function saved() { editing = false; notice = 'common.saved'; void load(); }
  async function remove(role: Role) {
    if (pending || role.isAdmin || !can('users.manage') || !window.confirm(t('common.confirmDelete'))) return;
    pending = true; error = ''; notice = '';
    try { await execute('delete_role', { id: role.id }); notice = 'common.deleted'; await load(); }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<div class="page">
  <header class="page-header"><h1>{t('users.title')}</h1>{#if can('users.manage')}<button class="primary" disabled={pending} onclick={() => edit(null)}><Plus size={18} />{t(tab === 'users' ? 'users.new' : 'users.newRole')}</button>{/if}</header>
  <Dialog bind:open={editing} wide={tab === 'roles'} title={t(tab === 'users' ? (selected === null ? 'users.new' : 'users.edit') : (selected === null ? 'users.newRole' : 'users.editRole'))}>{#if editing}{#key `${tab}-${selected}`}{#if tab === 'users'}<UserEditor embedded id={selected} onclose={() => editing = false} onsaved={saved} />{:else}<RoleEditor embedded id={selected} onclose={() => editing = false} onsaved={saved} />{/if}{/key}{/if}</Dialog>
    {#if can('users.manage')}<SignInMode />{/if}
    <nav class="tabs" aria-label={t('users.title')}><button class:active={tab === 'users'} aria-pressed={tab === 'users'} disabled={pending} onclick={() => { tab = 'users'; query = ''; page = 0; }}>{t('users.title')}</button><button class:active={tab === 'roles'} aria-pressed={tab === 'roles'} disabled={pending} onclick={() => { tab = 'roles'; query = ''; page = 0; }}>{t('users.roles')}</button></nav>
    <div class="toolbar section"><input class="search" aria-label={t('common.search')} placeholder={t('common.search')} bind:value={query} oninput={() => page = 0} /><button class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading || pending} onclick={() => void load()}><RefreshCw size={18} /></button></div>
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if notice}<p class="alert success" role="status">{t(notice)}</p>{/if}
    {#if loading}<p role="status">{t('common.loading')}</p>{:else if can('users.manage') && !error}
      <div class="table-wrap"><table>{#if tab === 'users'}<thead><tr><th>{t('users.username')}</th><th>{t('users.displayName')}</th><th>{t('users.role')}</th><th>{t('users.language')}</th><th>{t('common.status')}</th><th>{t('common.actions')}</th></tr></thead><tbody>{#each filteredUsers.slice(page * 25, (page + 1) * 25) as user (user.id)}<tr><td>{user.username}</td><td>{user.displayName}</td><td>{roles.find(role => role.id === user.roleId)?.name ?? t('common.none')}</td><td>{languages.find(language => language.code === user.language)?.name ?? user.language}</td><td><span class="badge" class:success={user.active}>{t(user.active ? 'common.active' : 'common.inactive')}</span></td><td><div class="actions"><button class="row-action" title={t('common.edit')} aria-label={`${t('common.edit')} ${user.displayName}`} disabled={pending} onclick={() => edit(user.id)}><Pencil size={16} />{t('common.edit')}</button></div></td></tr>{:else}<tr><td colspan="6" class="empty-state">{t('users.empty')}</td></tr>{/each}</tbody>
      {:else}<thead><tr><th>{t('common.name')}</th><th>{t('users.permissions')}</th><th>{t('common.actions')}</th></tr></thead><tbody>{#each filteredRoles.slice(page * 25, (page + 1) * 25) as role (role.id)}<tr><td>{role.name}</td><td>{#if role.isAdmin}<span class="badge success"><ShieldCheck size={14} />{t('users.allPermissions')}</span>{:else}{role.permissions.length}{/if}</td><td><div class="actions"><button class="row-action" title={t('common.edit')} aria-label={`${t('common.edit')} ${role.name}`} disabled={pending} onclick={() => edit(role.id)}><Pencil size={16} />{t('common.edit')}</button>{#if !role.isAdmin}<button class="row-action danger-action danger" title={t('users.deleteRole')} aria-label={`${t('users.deleteRole')} ${role.name}`} disabled={pending} onclick={() => void remove(role)}><Trash2 size={16} />{t('users.deleteRole')}</button>{/if}</div></td></tr>{:else}<tr><td colspan="3" class="empty-state">{t('common.empty')}</td></tr>{/each}</tbody>{/if}</table></div>
      <footer class="pagination"><span>{t('common.results', { count })}</span><div class="button-group"><button class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={page === 0 || pending} onclick={() => page--}><ChevronLeft size={18} />{t('common.previous')}</button><span>{t('common.pageOf', { page: page + 1, total: Math.max(1, Math.ceil(count / 25)) })}</span><button class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={(page + 1) * 25 >= count || pending} onclick={() => page++}>{t('common.next')}<ChevronRight size={18} /></button></div></footer>
    {/if}
</div>