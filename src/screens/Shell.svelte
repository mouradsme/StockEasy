<script lang="ts">
  import { onMount } from 'svelte';
  import { Store, ShoppingBasket, Wallet, Package, Boxes, Files, UsersRound, ChartNoAxesCombined, ShieldCheck, Settings2, Printer, SlidersHorizontal, LogOut, Activity, RefreshCw, PanelLeftClose, PanelLeftOpen, LayoutDashboard, Truck } from 'lucide-svelte';
  import { t } from '../lib/i18n.svelte';
  import { can, session, logout } from '../lib/session.svelte';
  import { router, navigate, confirmNavigation, type Route } from '../lib/router.svelte';
  import { stockIgnored, loadSettings, setting } from '../lib/settings.svelte';
  import { register, refreshRegister } from '../lib/register.svelte';
  import { errorMessage } from '../lib/errors';
  import { ensureTemplates } from '../lib/templateSeed';
  import { wizard, wizardPending, openWizard } from '../lib/wizard.svelte';
  import SetupWizard from './SetupWizard.svelte';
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
  import Dashboard from './Dashboard.svelte';
  import CustomerDetail from './CustomerDetail.svelte';
  import NotificationCenter from './NotificationCenter.svelte';
  import Supply from './Supply.svelte';
  import SupplierDetail from './SupplierDetail.svelte';
  let loading = $state(true);
  let error = $state('');
  let cartDirty = $state(false);
  let loggingOut = $state(false);
  let activity = $state(false);
  let collapsed = $state(readCollapsed());
  function readCollapsed() { try { return localStorage.getItem('stockeasy.sidebar') === 'collapsed'; } catch { return false; } }
  function toggleSidebar() { collapsed = !collapsed; try { localStorage.setItem('stockeasy.sidebar', collapsed ? 'collapsed' : 'expanded'); } catch {} }
  const groups = $derived([
    { heading:'overview', items:[
      { route:'dashboard', icon:LayoutDashboard, allowed:can('dashboard.view') } ] },
    { heading:'sales', items:[
      { route:'pos', icon:ShoppingBasket, allowed:can('pos.sell') },
      { route:'registers', icon:Wallet, allowed:!session.noRegisters && (can('registers.operate') || can('registers.manage')) } ] },
    { heading:'catalog', items:[
      { route:'products', icon:Package, allowed:can('products.view') },
      { route:'stock', icon:Boxes, allowed:!stockIgnored() && can('stock.view') },
      { route:'supply', icon:Truck, allowed:!stockIgnored() && can('supply.view') } ] },
    { heading:'management', items:[
      { route:'documents', icon:Files, allowed:can('documents.view') || can('documents.create') || can('stock.receive') },
      { route:'customers', icon:UsersRound, allowed:can('customers.edit') || can('documents.view') || can('customers.debts') },
      { route:'journal', icon:ChartNoAxesCombined, allowed:can('journal.view') || can('journal.activity') } ] },
    { heading:'administration', items:[
      { route:'templates', icon:Printer, allowed:can('templates.edit') },
      { route:'users', icon:ShieldCheck, allowed:can('users.manage') && !session.noLogin },
      { route:'settings', icon:Settings2, allowed:can('settings.edit') },
      { route:'preferences', icon:SlidersHorizontal, allowed:true } ] }
  ].map(group => ({ ...group, items:group.items.filter(item => item.allowed) })).filter(group => group.items.length));
  const menu = $derived(groups.flatMap(group => group.items));
  const initials = $derived((session.user?.displayName || session.user?.username || '?').split(/\s+/).filter(Boolean).slice(0, 2).map(part => part[0]?.toLocaleUpperCase()).join(''));
  const customerPage = $derived(router.current === 'customer' && (can('documents.view') || can('customers.debts')));
  const supplierPage = $derived(router.current === 'supplier' && can('supply.view'));
  const page = $derived(customerPage ? 'customer' : supplierPage ? 'supplier' : menu.some(item => item.route === router.current) ? router.current : menu[0]?.route ?? 'preferences');
  const navPage = $derived(page === 'customer' ? 'customers' : page === 'supplier' ? 'supply' : page);
  async function initialize() {
    loading = true; error = '';
    try {
      await loadSettings(); await refreshRegister();
      if (can('templates.edit')) void ensureTemplates().catch(() => {}); // one print template per kind of document
      if (wizardPending()) openWizard(); // first start: walk the owner through the basics
    }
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

<div class="app-shell" class:collapsed>
  <aside class="sidebar">
    <div class="brand"><span class="brand-mark"><Store size={19}/></span><span class="brand-name">{t('common.appName')}</span></div>
    <nav aria-label={t('common.menu')}>
      {#each groups as group}
        <div class="nav-group">
          <span class="nav-heading" aria-hidden={collapsed}>{t(`nav.${group.heading}`)}</span>
          {#each group.items as item}<button aria-current={navPage === item.route ? 'page' : undefined} title={collapsed ? t(`nav.${item.route}`) : undefined} onclick={() => navigate(item.route as Route)}><item.icon size={19}/><span class="nav-label">{t(`nav.${item.route}`)}</span></button>{/each}
        </div>
      {/each}
    </nav>
    <div class="sidebar-footer">
      <div class="user-chip"><span class="avatar" aria-hidden="true">{initials}</span><span class="user-meta"><strong class="truncate">{session.user?.displayName}</strong><small class="truncate">{session.user?.username}</small></span></div>
      <!-- Without sign-in the app always opens as the owner, so there is nothing to sign out of. -->
      {#if !session.noLogin && setting('auth.required', '1') !== '0'}<button class="ghost logout" title={collapsed ? t('common.logout') : undefined} onclick={signOut} disabled={loggingOut}><LogOut size={18}/><span class="nav-label">{t('common.logout')}</span></button>{/if}
      <button class="ghost collapse-toggle" aria-label={t(collapsed ? 'nav.expand' : 'nav.collapse')} title={t(collapsed ? 'nav.expand' : 'nav.collapse')} aria-expanded={!collapsed} onclick={toggleSidebar}>{#if collapsed}<PanelLeftOpen size={18}/>{:else}<PanelLeftClose size={18}/><span class="nav-label">{t('nav.collapse')}</span>{/if}</button>
    </div>
  </aside>
  <main class="main-content">
    <header class="topbar"><div class="topbar-title">{#if setting('company.name', '')}<span class="muted">{setting('company.name', '')}</span><span class="crumb-sep" aria-hidden="true">/</span>{/if}<strong>{t(`nav.${navPage}`)}</strong><div id="topbar-extra"></div></div><div class="topbar-actions"><NotificationCenter/>{#if !session.noRegisters}<button class="ghost register-pill" onclick={() => navigate('registers')} disabled={!can('registers.operate') && !can('registers.manage')}><Wallet size={17}/><span class:success={!!register.current} class="badge">{t(register.current ? 'registers.opened' : 'registers.noSession')}</span>{#if register.current}<span class="muted">{t('registers.session')} {register.current.id}</span>{/if}</button>{/if}</div></header>
    {#if error}<div class="page"><p class="alert error" role="alert">{error}</p><button onclick={initialize}><RefreshCw size={18}/>{t('common.retry')}</button></div>{/if}
    {#if loading}<p class="page" role="status">{t('common.loading')}</p>{:else if !error}
      {#if can('pos.sell')}<div hidden={page !== 'pos'}><Pos active={page === 'pos'} ondirty={value => cartDirty = value}/></div>{/if}
      {#if page === 'dashboard'}<Dashboard/>
      {:else if page === 'customer'}{#key router.params.id}<CustomerDetail/>{/key}
      {:else if page === 'supplier'}{#key router.params.id}<SupplierDetail/>{/key}
      {:else if page === 'supply'}<Supply/>
      {:else if page === 'registers'}<Registers/>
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
{#if wizard.open}<SetupWizard/>{/if}

<style>
  .brand-mark { display:grid; place-items:center; width:32px; height:32px; border-radius:9px; background:var(--sidebar-active-text); color:var(--sidebar-bg); flex-shrink:0; }
  .brand-name { white-space:nowrap; }
  .nav-group { display:flex; flex-direction:column; gap:.15rem; }
  .nav-label { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; }
  .sidebar-footer { display:grid; gap:.25rem; }
  .user-chip { display:flex; align-items:center; gap:.6rem; padding:.35rem .5rem .55rem; min-width:0; }
  .avatar { display:grid; place-items:center; width:32px; height:32px; border-radius:50%; background:var(--sidebar-active-bg); color:var(--sidebar-active-text); font:700 .8rem var(--font-heading); flex-shrink:0; }
  .user-meta { display:grid; min-width:0; line-height:1.25; }
  .user-meta small { color:var(--sidebar-muted); }
  .sidebar-footer button { justify-content:flex-start; color:var(--sidebar-muted); gap:.75rem; padding-inline:.65rem; }
  .sidebar-footer button:hover:not(:disabled) { background:var(--sidebar-hover); color:var(--sidebar-text); }
  @media (min-width: 851px) {
    .collapsed .brand { justify-content:center; padding-inline:0; }
    .collapsed .brand-name, .collapsed .nav-label, .collapsed .user-meta { position:absolute; width:1px; height:1px; overflow:hidden; clip-path:inset(50%); white-space:nowrap; }
    .collapsed .nav-heading { height:1px; padding:0; margin:.5rem .4rem; overflow:hidden; color:transparent; background:var(--sidebar-border); }
    .collapsed .sidebar nav button, .collapsed .sidebar-footer button { justify-content:center; padding-inline:0; }
    .collapsed .user-chip { justify-content:center; padding-inline:0; }
  }
  .topbar-title { display:flex; align-items:center; flex-wrap:wrap; gap:.5rem; min-width:0; font-size:.95rem; }
  #topbar-extra:not(:empty) { margin-inline-start:1rem; }
  .crumb-sep { color:var(--border); }
  .register-pill { gap:.5rem; }
  .topbar-actions { display:flex; align-items:center; gap:.35rem; }
  .journal-tabs { padding-bottom:0; }
  @media (max-width: 850px) { .collapse-toggle, .user-chip { display:none; } .sidebar-footer { display:flex; } }
</style>