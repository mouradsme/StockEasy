<script lang="ts">
  import { onMount } from 'svelte';
  import { ClipboardList, PackageCheck, Truck } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { errorMessage } from '../../lib/errors';
  import { t } from '../../lib/i18n.svelte';
  import { can } from '../../lib/session.svelte';
  import { quantity } from '../../lib/format';
  import QtyInput from '../../lib/ui/QtyInput.svelte';
  import type { PurchaseDraft, Suggestion } from './types';
  let { onprepare, revision = 0 }: { onprepare: (draft: PurchaseDraft) => void; revision?: number } = $props();
  interface Item extends Suggestion { picked: boolean; qty: number }
  let items = $state<Item[]>([]);
  let loading = $state(true);
  let error = $state('');
  let generation = 0;
  const groups = $derived.by(() => {
    const map = new Map<string, { supplierId: number | null; name: string; items: Item[] }>();
    for (const item of items) {
      const key = String(item.supplierId ?? 'none');
      if (!map.has(key)) map.set(key, { supplierId: item.supplierId, name: item.supplierName ?? t('supply.noSupplierYet'), items: [] });
      map.get(key)!.items.push(item);
    }
    return [...map.values()];
  });
  async function load() {
    const request = ++generation; loading = true; error = '';
    try {
      const rows = await execute<Suggestion[]>('restock_suggestions');
      if (request !== generation) return;
      items = rows.map(row => ({ ...row, picked: row.suggested > 0, qty: Math.max(row.suggested, 1000) }));
    } catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => () => { generation++; });
  $effect(() => { void revision; void load(); });
  function prepare(group: { supplierId: number | null; items: Item[] }) {
    const picked = group.items.filter(item => item.picked);
    onprepare({ supplierId: group.supplierId, lines: picked.map(item => ({ productId: item.productId, sku: item.sku, name: item.name, unit: item.unit, qty: item.qty, unitCost: item.cost, stockQty: item.stockQty })) });
  }
</script>

<p class="intro">{t('supply.restockIntro')}</p>
{#if error}<p class="alert error" role="alert">{error}</p>{/if}
{#if loading && !items.length}<p role="status">{t('common.loading')}</p>
{:else if !error && !items.length}
  <div class="card empty-state big-empty"><PackageCheck size={44} /><strong>{t('supply.allStocked')}</strong><span>{t('supply.allStockedHelp')}</span></div>
{:else}
  {#each groups as group (group.supplierId ?? 'none')}
    {@const count = group.items.filter(item => item.picked).length}
    <section class="card group">
      <header class="group-head">
        <h2><Truck size={20} />{group.name}</h2>
        {#if can('supply.edit')}<button class="primary" disabled={!count} onclick={() => prepare(group)}><ClipboardList size={18} />{t('supply.prepareOrder', { count })}</button>{/if}
      </header>
      <div class="table-wrap flat"><table>
        <thead><tr><th><span class="sr-only">{t('supply.include')}</span></th><th>{t('supply.product')}</th><th class="numeric">{t('supply.inStock')}</th><th class="numeric">{t('supply.minimum')}</th><th>{t('supply.toOrder')}</th></tr></thead>
        <tbody>
          {#each group.items as item (item.productId)}
            <tr class:dim={!item.picked}>
              <td><input type="checkbox" class="big-check" bind:checked={item.picked} aria-label={t('supply.includeProduct', { name: item.name })} /></td>
              <td><strong>{item.name}</strong>{#if item.onOrder > 0}<div class="field-help on-order">{t('supply.alreadyOrdered', { qty: quantity(item.onOrder), unit: item.unit })}</div>{/if}</td>
              <td class="numeric"><span class:empty={item.stockQty <= 0}>{quantity(item.stockQty)}</span> <span class="muted">{item.unit}</span></td>
              <td class="numeric muted">{quantity(item.threshold)}</td>
              <td><div class="qty-cell"><QtyInput bind:value={item.qty} min={1} disabled={!item.picked} aria-label={t('supply.quantityOf', { name: item.name })} /><span class="muted">{item.unit}</span></div></td>
            </tr>
          {/each}
        </tbody>
      </table></div>
    </section>
  {/each}
{/if}

<style>
  .intro { color: var(--muted); margin-bottom: 1rem; max-width: 70ch; }
  .big-empty { gap: .6rem; padding: 3.5rem 1rem; color: var(--text); }
  .big-empty strong { font-size: 1.2rem; }
  .big-empty span { color: var(--muted); }
  .group { padding: 1rem 1.1rem; margin-bottom: 1rem; display: grid; gap: .75rem; }
  .group-head { display: flex; justify-content: space-between; align-items: center; gap: 1rem; flex-wrap: wrap; }
  .group-head h2 { display: flex; align-items: center; gap: .5rem; font-size: 1.15rem; }
  .flat { box-shadow: none; }
  .big-check { width: 1.35rem; height: 1.35rem; accent-color: var(--primary); cursor: pointer; }
  tr.dim td:not(:first-child) { opacity: .5; }
  .empty { color: var(--danger); font-weight: 700; }
  .on-order { color: var(--warning); }
  .qty-cell { display: flex; align-items: center; gap: .5rem; }
  .qty-cell :global(.field) { width: 7rem; }
  .qty-cell :global(input) { text-align: center; font-weight: 600; }
</style>
