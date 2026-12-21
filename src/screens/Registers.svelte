<script lang="ts">
  import DateInput from '../lib/ui/DateInput.svelte';
  import { date as formatDate, group } from '../lib/format';
  import { onMount } from 'svelte';
  import { Plus, Pencil, Check, Star, Trash2, Monitor, Unlock, Sparkles, Wallet, Lock, ArrowLeftRight, FileText, RefreshCw, ChevronLeft, ChevronRight, ArrowLeft, X, Save } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { formatError } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can, session } from '../lib/session.svelte';
  import { register, selectRegister, refreshRegister, autoRegister, type Register, type OpenSession } from '../lib/register.svelte';
  import { loadSettings, setting, settingEnabled } from '../lib/settings.svelte';
  import { fixed } from '../lib/money';
  import RegisterOpenDialog from './RegisterOpenDialog.svelte';
  import CashMoveDialog from './CashMoveDialog.svelte';
  import RegisterCloseDialog from './RegisterCloseDialog.svelte';
  import RegisterReport from './RegisterReport.svelte';

  interface HistoryRow { id: number; registerId: number; userId: number; openingFloat: number; openedAt: string; closedAt: string | null; expectedCash: number | null; countedCash: number | null; difference: number | null; note: string }
  let rows = $state<Register[]>([]);
  let history = $state<HistoryRow[]>([]);
  let tab = $state<'registers' | 'history'>('registers');
  let loading = $state(false);
  let historyLoading = $state(false);
  let pending = $state(false);
  let error = $state('');
  let historyError = $state('');
  let notice = $state('');
  let historyRegister = $state<number | null>(null);
  let from = $state('');
  let to = $state('');
  let offset = $state(0);
  const limit = 25;
  let reportId = $state<number | null>(null);
  let opening = $state(false);
  let openingId = $state<number | undefined>();
  let moving = $state(false);
  let movingId = $state<number | undefined>();
  let closing = $state(false);
  let closingId = $state<number | undefined>();
  let editing = $state(false);
  let editor: HTMLDialogElement;
  const componentId = $props.id();
  const headingId = `${componentId}-register-title`;
  let editId = $state<number | null>(null);
  let name = $state('');
  let active = $state(true);
  let isDefault = $state(false);
  let editError = $state('');
  let generation = 0;
  let historyGeneration = 0;
  const auto = $derived(autoRegister());
  const canSeeTotals = $derived(can('registers.manage') || (can('registers.operate') && !settingEnabled('registers.blindClose', true)));
  const busy = $derived(loading || pending || register.loading);
  const workstation = $derived(rows.find(item => item.id === register.id));
  const page = $derived(history.slice(offset, offset + limit));
  function money(value: number) { return `${group(fixed(value, Number(setting('currency.decimals', '2'))))} ${setting('currency.symbol')}`; }
  function owns(current: OpenSession) { return current.userId === session.user?.userId || can('registers.manage'); }

  async function loadHistory(reset = false) {
    const request = ++historyGeneration;
    if (reset) offset = 0;
    history = []; historyError = '';
    if (!can('registers.manage')) { historyLoading = false; return; }
    if (from && to && from > to) { historyError = t('errors.invalidDate'); historyLoading = false; return; }
    historyLoading = true;
    const filter = { registerId: historyRegister, from: from || null, to: to || null };
    try {
      const closed = new Map<number, HistoryRow>();
      let batchOffset = 0;
      while (true) {
        const result = await execute<{ rows: HistoryRow[]; total: number }>('register_sessions', { ...filter, limit: 500, offset: batchOffset });
        if (request !== historyGeneration) return;
        for (const item of result.rows) if (item.closedAt) closed.set(item.id, item);
        batchOffset += result.rows.length;
        if (batchOffset >= result.total || result.rows.length === 0) break;
      }
      history = [...closed.values()].sort((left, right) => right.id - left.id);
      if (offset >= history.length) offset = Math.max(0, Math.floor((history.length - 1) / limit) * limit);
    } catch (cause) { if (request === historyGeneration) historyError = formatError(cause); }
    finally { if (request === historyGeneration) historyLoading = false; }
  }
  async function load() {
    const request = ++generation;
    loading = true; error = '';
    try {
      const [result] = await Promise.all([execute<Register[]>('list_registers'), loadSettings()]);
      if (request !== generation) return;
      rows = result;
      const selected = result.find(item => item.id === register.id);
      if (register.id !== null && (!selected || (!selected.active && !selected.openSession))) await selectRegister(null);
      else await refreshRegister();
    } catch (cause) { if (request === generation) error = formatError(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; historyGeneration++; }; });
  $effect(() => {
    if (!editor) return;
    if (editing && !editor.open) editor.showModal();
    else if (!editing && editor.open) editor.close();
  });
  async function choose(id: number) {
    if (busy) return;
    pending = true; error = '';
    try { await selectRegister(id); }
    catch (cause) { error = formatError(cause); }
    finally { pending = false; }
  }
  function edit(item?: Register) {
    editId = item?.id ?? null; name = item?.name ?? ''; active = item?.active ?? true; isDefault = item?.isDefault ?? false; editError = ''; editing = true;
  }
  async function save() {
    if (pending || !can('registers.manage')) return;
    if (!name.trim() || new TextEncoder().encode(name.trim()).length > 100) { editError = t('errors.invalid'); return; }
    pending = true; editError = ''; notice = '';
    try {
      await execute<{ id: number }>('save_register', { id: editId, name: name.trim(), active, isDefault });
      editing = false; notice = 'common.saved';
      await load();
    } catch (cause) { editError = formatError(cause); }
    finally { pending = false; }
  }
  async function makeDefault(item: Register) {
    if (busy || !can('registers.manage')) return;
    pending = true; error = ''; notice = '';
    try { await execute('save_register', { id: item.id, name: item.name, active: true, isDefault: true }); notice = 'common.saved'; await load(); }
    catch (cause) { error = formatError(cause); }
    finally { pending = false; }
  }
  async function remove(item: Register) {
    if (busy || !can('registers.manage') || item.isDefault || !window.confirm(t('registers.deleteConfirm', { name: item.name }))) return;
    pending = true; error = ''; notice = '';
    try {
      await execute('delete_register', { id: item.id });
      if (register.id === item.id) await selectRegister(null);
      notice = 'common.deleted'; await load();
    } catch (cause) { error = formatError(cause); }
    finally { pending = false; }
  }
  async function mutated() {
    notice = 'common.success';
    await load();
    if (tab === 'history') await loadHistory();
  }
  async function closed() {
    await mutated();
    reportId = closingId ?? null;
  }
</script>

<div class="page">
  <header class="page-header"><h1>{t('registers.title')}</h1><div class="button-group">{#if reportId !== null}<button type="button" onclick={() => reportId = null}><ArrowLeft size={18} />{t('common.back')}</button>{:else}<button type="button" class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={busy || historyLoading} onclick={() => { void load(); if (tab === 'history') void loadHistory(); }}><RefreshCw size={18} /></button>{#if can('registers.manage')}<button type="button" class="primary" disabled={busy} onclick={() => edit()}><Plus size={18} />{t('registers.new')}</button>{/if}{/if}</div></header>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  {#if notice}<p class="alert success" role="status">{t(notice)}</p>{/if}
  {#if reportId !== null}<RegisterReport sessionId={reportId} />{:else}
    {#if auto}<section class="auto-till section" aria-label={t('registers.autoTitle')}>
      <div class="auto-head"><span class="auto-icon"><Sparkles size={22} /></span><div><h2>{t('registers.autoTitle')}</h2><p class="muted">{t('registers.autoHelp')}</p></div></div>
      {#if register.current}<dl class="auto-facts">
        <div><dt>{t('registers.autoSince')}</dt><dd>{formatDate(register.current.openedAt)}</dd></div>
        <div><dt>{t('registers.openingFloat')}</dt><dd>{money(register.current.openingFloat)}</dd></div>
        <div><dt>{t('print.register')}</dt><dd>{rows.find(item => item.id === register.current?.registerId)?.name ?? ''}</dd></div>
      </dl>
      <div class="auto-actions">
        {#if can('registers.operate')}<button type="button" class="big" disabled={busy} onclick={() => { movingId = register.current!.id; moving = true; }}><Wallet size={20} />{t('registers.autoCashMove')}</button>{/if}
        {#if canSeeTotals}<button type="button" class="big" disabled={busy} onclick={() => reportId = register.current!.id}><FileText size={20} />{t('registers.autoDetail')}</button>{/if}
        {#if can('registers.operate')}<button type="button" class="big" disabled={busy} onclick={() => { closingId = register.current!.id; closing = true; }}><Lock size={20} />{t('registers.autoCount')}</button>{/if}
      </div>
      <p class="field-help">{t('registers.autoCountHelp')}</p>{:else if !register.loading}<p class="alert error" role="alert">{t('pos.registerAutoFailed')}</p>{/if}
    </section>{:else}<div class="toolbar"><Monitor size={18} /><span>{t('registers.selected')}: <strong>{workstation?.name ?? t('registers.noRegister')}</strong></span>{#if register.loading}<span role="status">{t('common.loading')}</span>{:else if register.id !== null}<span class="badge" class:success={!!register.current}>{t(register.current ? 'registers.opened' : 'registers.noSession')}</span>{/if}</div>{/if}
    {#if can('registers.manage')}<nav class="tabs" aria-label={t('registers.title')}><button type="button" class:active={tab === 'registers'} aria-pressed={tab === 'registers'} disabled={busy} onclick={() => tab = 'registers'}>{t('registers.title')}</button><button type="button" class:active={tab === 'history'} aria-pressed={tab === 'history'} disabled={busy} onclick={() => { tab = 'history'; void loadHistory(); }}>{t('registers.history')}</button></nav>{/if}
    {#if tab === 'registers'}
      {#if loading}<p role="status">{t('common.loading')}</p>{:else}<div class="table-wrap section"><table><thead><tr><th>{t('registers.name')}</th><th>{t('common.status')}</th><th>{t('registers.session')}</th><th>{t('registers.openedBy')}</th><th>{t('registers.openedAt')}</th><th>{t('common.actions')}</th></tr></thead><tbody>
        {#each rows as item (item.id)}<tr aria-selected={item.id === register.id}>
          <td><strong>{item.name}</strong>{#if item.isDefault} <span class="badge success"><Star size={12} />{t('registers.default')}</span>{/if}{#if item.id === register.id}<div class="field-help">{t('registers.selected')}</div>{/if}</td>
          <td><span class="badge" class:success={item.active}>{t(item.active ? 'common.active' : 'common.inactive')}</span></td>
          <td>{#if item.openSession}<span class="badge success">{t('registers.opened')} #{item.openSession.id}</span>{:else}{t('registers.noSession')}{/if}</td>
          <td>{item.openSession?.userId ?? t('common.none')}</td><td>{item.openSession?.openedAt ?? t('common.none')}</td>
          <td><div class="actions">
            {#if !auto}<button type="button" class="row-action" title={t('registers.select')} aria-label={`${t('registers.select')} ${item.name}`} disabled={busy || !item.active || item.id === register.id} onclick={() => void choose(item.id)}>{#if item.id === register.id}<Check size={18} />{:else}<Monitor size={18} />{/if}{t('registers.select')}</button>{/if}
            {#if can('registers.manage')}<button type="button" class="row-action" title={t('common.edit')} aria-label={`${t('common.edit')} ${item.name}`} disabled={busy} onclick={() => edit(item)}><Pencil size={18} />{t('common.edit')}</button>{#if !item.isDefault}<button type="button" class="row-action" title={t('registers.makeDefault')} aria-label={`${t('registers.makeDefault')} ${item.name}`} disabled={busy || !item.active} onclick={() => void makeDefault(item)}><Star size={18} />{t('registers.makeDefault')}</button><button type="button" class="row-action danger-action danger" title={t('common.delete')} aria-label={`${t('common.delete')} ${item.name}`} disabled={busy || !!item.openSession} onclick={() => void remove(item)}><Trash2 size={18} />{t('common.delete')}</button>{/if}{/if}
            {#if can('registers.operate') && item.active && !item.openSession && !auto}<button type="button" title={t('registers.open')} disabled={busy} onclick={() => { openingId = item.id; opening = true; }}><Unlock size={18} />{t('registers.open')}</button>{/if}
            {#if item.openSession && owns(item.openSession)}
              {#if can('registers.operate')}<button type="button" class="row-action" title={t('registers.cashMove')} aria-label={`${t('registers.cashMove')} ${item.name}`} disabled={busy} onclick={() => { movingId = item.openSession!.id; moving = true; }}><ArrowLeftRight size={18} />{t('registers.cashMove')}</button><button type="button" title={t('registers.close')} disabled={busy} onclick={() => { closingId = item.openSession!.id; closing = true; }}><Lock size={18} />{t('registers.close')}</button>{/if}
              {#if (can('registers.manage') || can('registers.operate')) && !settingEnabled('registers.blindClose', true)}<button type="button" class="row-action" title={t('registers.report')} aria-label={`${t('registers.report')} ${item.name}`} disabled={busy} onclick={() => reportId = item.openSession!.id}><FileText size={18} />{t('registers.report')}</button>{/if}
            {/if}
          </div></td>
        </tr>{:else}<tr><td colspan="6" class="empty-state">{t('common.empty')}</td></tr>{/each}
      </tbody></table></div>{/if}
    {:else if can('registers.manage')}
      <form class="toolbar section" onsubmit={(event) => { event.preventDefault(); void loadHistory(true); }}>
        <label class="field">{t('print.register')}<select bind:value={historyRegister} disabled={pending} onchange={() => void loadHistory(true)}><option value={null}>{t('common.all')}</option>{#each rows as item (item.id)}<option value={item.id}>{item.name}</option>{/each}</select></label>
        <label class="field">{t('common.from')}<DateInput bind:value={from} max={to || undefined} onchange={() => void loadHistory(true)} /></label><label class="field">{t('common.to')}<DateInput bind:value={to} min={from || undefined} onchange={() => void loadHistory(true)} /></label>
        <button type="submit" disabled={historyLoading}>{t('common.filter')}</button>
      </form>
      {#if historyError}<p class="alert error" role="alert">{historyError}</p>{/if}
      {#if historyLoading}<p role="status">{t('common.loading')}</p>{:else if !historyError}<div class="table-wrap"><table><thead><tr><th>{t('registers.session')}</th><th>{t('print.register')}</th><th>{t('registers.openedBy')}</th><th>{t('registers.openedAt')}</th><th>{t('registers.closedAt')}</th><th class="numeric">{t('registers.countedCash')}</th><th class="numeric">{t('registers.difference')}</th><th>{t('common.actions')}</th></tr></thead><tbody>
        {#each page as item (item.id)}<tr><td>{item.id}</td><td>{rows.find(row => row.id === item.registerId)?.name ?? item.registerId}</td><td>{item.userId}</td><td>{formatDate(item.openedAt)}</td><td>{formatDate(item.closedAt)}</td><td class="numeric">{item.countedCash === null ? t('common.none') : money(item.countedCash)}</td><td class="numeric">{item.difference === null ? t('common.none') : money(item.difference)}</td><td><button type="button" class="row-action" title={t('registers.report')} aria-label={`${t('registers.report')} ${item.id}`} onclick={() => reportId = item.id}><FileText size={18} />{t('registers.report')}</button></td></tr>{:else}<tr><td colspan="8" class="empty-state">{t('common.empty')}</td></tr>{/each}
      </tbody></table></div><footer class="pagination"><span>{t('common.results', { count: history.length })}</span><div class="button-group"><button type="button" class="row-action" title={t('common.previous')} aria-label={t('common.previous')} disabled={offset === 0} onclick={() => offset -= limit}><ChevronLeft size={18} />{t('common.previous')}</button><span>{t('common.pageOf', { page: Math.floor(offset / limit) + 1, total: Math.max(1, Math.ceil(history.length / limit)) })}</span><button type="button" class="row-action" title={t('common.next')} aria-label={t('common.next')} disabled={offset + limit >= history.length} onclick={() => offset += limit}><ChevronRight size={18} /></button></div></footer>{/if}
    {/if}
  {/if}
</div>

<RegisterOpenDialog bind:open={opening} registerId={openingId} ondone={mutated} />
<CashMoveDialog bind:open={moving} sessionId={movingId} ondone={mutated} />
<RegisterCloseDialog bind:open={closing} sessionId={closingId} ondone={closed} />

<dialog bind:this={editor} class="dialog" aria-labelledby={headingId} aria-busy={pending} oncancel={(event) => { if (pending) event.preventDefault(); }} onclose={() => editing = false}>
  <header class="dialog-header"><h2 id={headingId}>{t(editId === null ? 'registers.new' : 'common.edit')}</h2><button type="button" class="icon-button ghost" title={t('common.close')} aria-label={t('common.close')} disabled={pending} onclick={() => editing = false}><X size={18} /></button></header>
  <form onsubmit={(event) => { event.preventDefault(); void save(); }}><div class="dialog-body form-grid">
    {#if editError}<p class="alert error full" role="alert">{editError}</p>{/if}
    <label class="field full">{t('registers.name')}<input bind:value={name} required maxlength={100} disabled={pending} /></label>
    <label class="checkbox full"><input type="checkbox" bind:checked={active} disabled={pending || isDefault || !!rows.find(item => item.id === editId)?.openSession} />{t('registers.active')}</label>
    <label class="checkbox full"><input type="checkbox" bind:checked={isDefault} disabled={pending || !!rows.find(item => item.id === editId)?.isDefault} onchange={() => { if (isDefault) active = true; }} />{t('registers.defaultHint')}</label>
  </div><footer class="dialog-footer"><button type="button" disabled={pending} onclick={() => editing = false}>{t('common.cancel')}</button><button type="submit" disabled={pending || !can('registers.manage')}><Save size={18} />{t(pending ? 'common.saving' : 'common.save')}</button></footer></form>
</dialog>

<style>
  .auto-till { display: grid; gap: 1rem; padding: 1.25rem; border: 2px solid color-mix(in srgb, var(--success) 35%, var(--border)); border-radius: var(--radius-lg); background: var(--success-soft); }
  .auto-head { display: flex; gap: 1rem; align-items: flex-start; }
  .auto-head h2 { margin: 0 0 .25rem; font-size: 1.2rem; }
  .auto-head p { margin: 0; max-width: 60ch; }
  .auto-icon { display: grid; place-items: center; width: 2.75rem; height: 2.75rem; border-radius: 50%; background: var(--success); color: var(--surface); flex-shrink: 0; }
  .auto-facts { display: flex; flex-wrap: wrap; gap: 1.5rem; margin: 0; }
  .auto-facts dt { color: var(--muted); font-size: .88rem; }
  .auto-facts dd { margin: .15rem 0 0; font-weight: 700; font-size: 1.1rem; }
  .auto-actions { display: flex; flex-wrap: wrap; gap: .75rem; }
  .auto-till .field-help { margin: 0; }
</style>
