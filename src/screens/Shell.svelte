<script lang="ts">
  import { onMount } from 'svelte';
  import { Store, ShoppingBasket, Wallet, Package, Boxes, Files, UsersRound, ChartNoAxesCombined, ShieldCheck, Settings2, Printer, SlidersHorizontal, LogOut, Activity, RefreshCw } from 'lucide-svelte';
  import { t } from '../lib/i18n.svelte';
  import { can, session, logout } from '../lib/session.svelte';
  import { router, navigate, confirmNavigation, type Route } from '../lib/router.svelte';
  import { loadSettings, setting } from '../lib/settings.svelte';
  import { register, refreshRegister } from '../lib/register.svelte';
  import { errorMessage } from '../lib/errors';
  import Pos from './Pos.svelte';
  import Registers from './Registers.svelte';
  import Products from './Products.svelte';
  import Stock from './Stock.svelte';
  import Documents from './Documents.svelte';
  import Customers from './Customers.svelte';
  import Journal from './Journal.svelte';
  import ActivityLog from './ActivityLog.svelte';
  import Users from './Users.svelte';
  import Settings from './Settings.svelte';
  import Templates from './Templates.svelte';
  import Preferences from './Preferences.svelte';
  let loading = $state(true);
  let error = $state('');
  let cartDirty = $state(false);
  let loggingOut = $state(false);
  let activity = $state(false);
  const menu = $derived([
    { route:'pos', icon:ShoppingBasket, allowed:can('pos.sell') },
    { route:'registers', icon:Wallet, allowed:can('registers.operate') || can('registers.manage') },
    { route:'products', icon:Package, allowed:can('products.view') },
    { route:'stock', icon:Boxes, allowed:can('stock.view') },
    { route:'documents', icon:Files, allowed:can('documents.view') || can('documents.create') || can('stock.receive') },
    { route:'customers', icon:UsersRound, allowed:can('customers.edit') },
    { route:'journal', icon:ChartNoAxesCombined, allowed:can('journal.view') || can('journal.activity') },
    { route:'templates', icon:Printer, allowed:can('templates.edit') },
    { route:'users', icon:ShieldCheck, allowed:can('users.manage') },
    { route:'settings', icon:Settings2, allowed:can('settings.edit') },
    { route:'preferences', icon:SlidersHorizontal, allowed:true }
  ].filter(item => item.allowed));
  const page = $derived(menu.some(item => item.route === router.current) ? router.current : menu[0]?.route ?? 'preferences');
  async function initialize() {
    loading = true; error = '';
    try { await Promise.all([loadSettings(), refreshRegister()]); }
    catch (cause) { error = errorMessage(cause); }
    finally { loading = false; }
  }
  async function signOut() {
    if (loggingOut || !confirmNavigation() || (cartDirty && !window.confirm(t('common.unsavedChanges')))) return;
    loggingOut = true;
    try { await logout(); } catch (cause) { error = errorMessage(cause); } finally { loggingOut = false; }
  }
  onMount(initialize);
</script>

<div class="app-shell">
  <aside class="sidebar">
    <div class="brand"><Store size={25}/>{t('common.appName')}</div>
    <nav aria-label={t('common.menu')}>
      {#each menu as item}<button aria-current={page === item.route ? 'page' : undefined} onclick={() => navigate(item.route as Route)}><item.icon size={19}/><span>{t(`nav.${item.route}`)}</span></button>{/each}
    </nav>
    <div class="sidebar-footer"><strong>{session.user?.displayName}</strong><small>{session.user?.username}</small><button class="ghost" onclick={signOut} disabled={loggingOut}><LogOut size={18}/>{t('common.logout')}</button></div>
  </aside>
  <main class="main-content">
    <header class="topbar"><strong>{setting('company.name', t('common.appName'))}</strong><button class="ghost" onclick={() => navigate('registers')} disabled={!can('registers.operate') && !can('registers.manage')}><Wallet size={17}/><span class:success={!!register.current} class="badge">{t(register.current ? 'registers.opened' : 'registers.noSession')}</span>{#if register.current}<span class="muted">{t('registers.session')} {register.current.id}</span>{/if}</button></header>
    {#if error}<div class="page"><p class="alert error" role="alert">{error}</p><button onclick={initialize}><RefreshCw size={18}/>{t('common.retry')}</button></div>{/if}
    {#if loading}<p class="page" role="status">{t('common.loading')}</p>{:else if !error}
      {#if can('pos.sell')}<div hidden={page !== 'pos'}><Pos ondirty={value => cartDirty = value}/></div>{/if}
      {#if page === 'registers'}<Registers/>
      {:else if page === 'products'}<Products/>
      {:else if page === 'stock'}<Stock/>
      {:else if page === 'documents'}<Documents kind={!can('documents.view') && can('stock.receive') ? 'receipt' : undefined}/>
      {:else if page === 'customers'}<Customers/>
      {:else if page === 'journal'}
        {#if can('journal.activity') && can('journal.view')}<div class="page journal-tabs"><nav class="tabs" aria-label={t('nav.journal')}><button class:active={!activity} onclick={() => activity = false}><ChartNoAxesCombined size={17}/>{t('nav.journal')}</button><button class:active={activity} onclick={() => activity = true}><Activity size={17}/>{t('nav.activity')}</button></nav></div>{/if}
        {#if activity || !can('journal.view')}<ActivityLog/>{:else}<Journal/>{/if}
      {:else if page === 'users'}<Users/>
      {:else if page === 'settings'}<Settings/>
      {:else if page === 'templates'}<Templates/>
      {:else if page === 'preferences'}<Preferences/>{/if}
    {/if}
  </main>
</div>

<style>
  .brand { display:flex; gap:.6rem; align-items:center; }
  .brand :global(svg) { color:var(--primary); }
  .sidebar-footer { display:grid; gap:.35rem; padding-inline:.65rem; }
  .sidebar-footer small { color:var(--muted); }
  .sidebar-footer button { justify-content:flex-start; padding-inline:0; margin-top:.35rem; }
  .journal-tabs { padding-bottom:0; }
</style>