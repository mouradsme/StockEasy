<script lang="ts">
  import { stockIgnored } from '../lib/settings.svelte';
  import { onMount } from 'svelte';
  import { Bell, PackageX, HandCoins, X } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { navigate, router } from '../lib/router.svelte';
  import { date as formatDate, money, quantity } from '../lib/format';
  import { toast } from '../lib/ui/toast.svelte.ts';

  interface DebtNote { type: 'document' | 'debt'; id: number; kind: string; number: string | null; customerId: number; customerName: string; balance: number; reason: string; days: number; dueDate: string | null }
  interface StockNote { id: number; name: string; unit: string; stockQty: number; threshold: number }
  interface Notes { reminderDays: number; stock: StockNote[]; stockCount: number; debts: DebtNote[]; debtCount: number }
  let notes = $state<Notes | null>(null);
  let open = $state(false);
  let panel = $state<HTMLElement>();
  let button = $state<HTMLButtonElement>();
  const stockCount = $derived(stockIgnored() ? 0 : notes?.stockCount ?? 0);
  const count = $derived(stockCount + (notes?.debtCount ?? 0));
  let announced = false;

  async function refresh() {
    try {
      notes = await execute<Notes>('notifications');
      if (!announced && notes.debtCount > 0) { announced = true; toast('notifications.reminderToast', 'warning', { count: notes.debtCount, days: notes.reminderDays }); }
    } catch { /* notifications are best effort */ }
  }
  onMount(() => {
    const timer = setInterval(() => void refresh(), 5 * 60 * 1000);
    let pending: ReturnType<typeof setTimeout> | undefined;
    const changed = () => { clearTimeout(pending); pending = setTimeout(() => void refresh(), 400); };
    window.addEventListener('stockeasy:changed', changed);
    const outside = (event: PointerEvent) => { if (open && !panel?.contains(event.target as Node) && !button?.contains(event.target as Node)) open = false; };
    document.addEventListener('pointerdown', outside);
    return () => { clearInterval(timer); clearTimeout(pending); window.removeEventListener('stockeasy:changed', changed); document.removeEventListener('pointerdown', outside); };
  });
  $effect(() => { void router.current; void refresh(); });
  function go(action: () => void) { open = false; action(); }
  function debtLabel(item: DebtNote) {
    return item.type === 'debt' ? (item.reason || t(item.kind === 'weOwe' ? 'customers.weOweThem' : 'customers.theyOweUs')) : `${t(`documents.${item.kind}`)} ${item.number ?? ''}`;
  }
</script>

<div class="notify">
  <button bind:this={button} type="button" class="ghost icon-button bell" aria-haspopup="true" aria-expanded={open} aria-label={t('notifications.title', { count })} title={t('notifications.title', { count })} onclick={() => { open = !open; if (open) void refresh(); }} onkeydown={(event) => { if (event.key === 'Escape') open = false; }}>
    <Bell size={18} />{#if count}<span class="count">{count > 99 ? '99+' : count}</span>{/if}
  </button>
  {#if open}
    <div bind:this={panel} class="panel card" role="dialog" aria-label={t('notifications.heading')} tabindex="-1" onkeydown={(event) => { if (event.key === 'Escape') { open = false; button?.focus(); } }}>
      <header><strong>{t('notifications.heading')}</strong><button type="button" class="icon-button ghost" aria-label={t('common.close')} onclick={() => open = false}><X size={16} /></button></header>
      {#if !count}<p class="empty">{t('notifications.empty')}</p>{/if}
      {#if notes?.debtCount}
        <section><h3><HandCoins size={15} />{t('notifications.debts', { count: notes.debtCount, days: notes.reminderDays })}</h3>
          <ul>{#each notes.debts.slice(0, 8) as item (`${item.type}-${item.id}`)}<li><button type="button" onclick={() => go(() => navigate('customer', { id: String(item.customerId) }))}>
            <span class="main"><strong>{item.customerName}</strong><small>{debtLabel(item)} · {item.dueDate ? t('customers.dueOn', { date: formatDate(item.dueDate) }) : t('customers.days', { count: item.days })}</small></span>
            <span class="amount" class:we={item.balance < 0}>{item.balance < 0 ? t('notifications.weOwe') : t('notifications.theyOwe')} {money(Math.abs(item.balance))}</span>
          </button></li>{/each}</ul>
        </section>
      {/if}
      {#if notes && stockCount}
        <section><h3><PackageX size={15} />{t('notifications.stock', { count: notes.stockCount })}</h3>
          <ul>{#each notes.stock.slice(0, 8) as item (item.id)}<li><button type="button" disabled={!can('stock.view')} onclick={() => go(() => navigate('stock', { low: '1' }))}>
            <span class="main"><strong>{item.name}</strong><small>{t('notifications.threshold', { value: quantity(item.threshold) })}</small></span>
            <span class="badge" class:danger={item.stockQty <= 0} class:warning={item.stockQty > 0}>{quantity(item.stockQty)} {item.unit}</span>
          </button></li>{/each}</ul>
          {#if notes.stockCount > 8}<button type="button" class="link-button more" onclick={() => go(() => navigate('stock', { low: '1' }))}>{t('dashboard.seeAll', { count: notes.stockCount })}</button>{/if}
        </section>
      {/if}
    </div>
  {/if}
</div>

<style>
  .notify { position: relative; }
  .bell { position: relative; }
  .count { position: absolute; top: 2px; inset-inline-end: 0; min-width: 18px; height: 18px; padding: 0 4px; border-radius: 999px; background: var(--danger); color: var(--on-primary); font: 700 .68rem/18px var(--font-body); text-align: center; }
  .panel { position: absolute; top: calc(100% + 6px); inset-inline-end: 0; width: min(380px, calc(100vw - 2rem)); max-height: min(70vh, 560px); overflow: auto; z-index: 30; box-shadow: var(--shadow); padding: .5rem 0; animation: rise-in .16s ease-out; }
  header { display: flex; align-items: center; justify-content: space-between; padding: .25rem .5rem .4rem 1rem; }
  section { border-top: 1px solid var(--border); padding: .5rem 0; }
  h3 { display: flex; align-items: center; gap: .4rem; font-size: .78rem; text-transform: uppercase; letter-spacing: .04em; color: var(--muted); padding: .25rem 1rem; margin: 0; }
  ul { list-style: none; margin: 0; padding: 0; }
  li button { width: 100%; display: flex; align-items: center; justify-content: space-between; gap: .75rem; border: 0; border-radius: 0; box-shadow: none; background: none; padding: .45rem 1rem; min-height: 0; text-align: start; font-weight: 400; }
  li button:hover:not(:disabled) { background: var(--surface-alt); }
  .main { display: grid; min-width: 0; }
  .main strong, .main small { overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .main small { color: var(--muted); }
  .amount { font-variant-numeric: tabular-nums; font-size: .85rem; font-weight: 650; white-space: nowrap; color: var(--text); }
  .amount.we { color: var(--warning); }
  .empty { padding: .75rem 1rem; color: var(--muted); margin: 0; }
  .more { margin: .25rem 1rem 0; }
  @media (prefers-reduced-motion: reduce) { .panel { animation: none; } }
</style>
