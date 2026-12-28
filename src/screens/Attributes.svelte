<script lang="ts">
  import { onMount } from 'svelte';
  import { Plus, Pencil, Trash2, Save, RefreshCw } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { errorMessage } from '../lib/errors';
  import { t } from '../lib/i18n.svelte';
  import { can } from '../lib/session.svelte';
  import { SIZE_UNITS, convertSize, DIMENSIONS, listAttributes, type Attribute } from '../lib/catalog/catalog';

  /** Attributes describe products (thickness, length, faces…) and are the axes variants are generated from, except those typed at the counter. */
  let rows = $state<Attribute[]>([]);
  let id = $state<number | null>(null);
  let name = $state('');
  let unit = $state('');
  let position = $state(0);
  let values = $state('');
  let atSale = $state(false);
  let dimension = $state<Attribute['dimension']>('');
  let editing = $state(false);
  let loading = $state(true);
  let pending = $state(false);
  let error = $state('');
  let notice = $state('');
  let query = $state('');
  let generation = 0;
  const filtered = $derived(rows.filter(row => `${row.name} ${row.values.join(' ')}`.toLocaleLowerCase().includes(query.toLocaleLowerCase())));
  async function load() {
    const request = ++generation; loading = true; error = '';
    try { const result = await listAttributes(); if (request === generation) rows = result; }
    catch (cause) { if (request === generation) error = errorMessage(cause); }
    finally { if (request === generation) loading = false; }
  }
  onMount(() => { void load(); return () => { generation++; }; });
  function edit(row?: Attribute) {
    id = row?.id ?? null; name = row?.name ?? ''; unit = row?.unit ?? ''; position = row?.position ?? rows.length;
    values = row?.values.join(', ') ?? ''; atSale = row?.atSale ?? false; dimension = row?.dimension ?? ''; editing = true; notice = '';
  }
  /** The stored sizes stay the same length when their unit changes, so the numbers are rewritten. */
  function changeUnit(next: string) {
    values = parseValues(values).map(value => convertSize(value, unit || 'm', next)).join(', ');
    unit = next;
  }
  /** Values typed separated by commas, semicolons or new lines; a decimal comma between digits is kept. */
  function parseValues(text: string): string[] {
    const items = text.split(/[;\n]|,(?!\d)|(?<!\d),/).map(item => item.trim()).filter(Boolean);
    return [...new Map(items.map(item => [item.toLocaleLowerCase(), item])).values()];
  }
  async function save(event: SubmitEvent) {
    event.preventDefault(); if (pending || !can('products.edit')) return;
    pending = true; error = '';
    try { await execute('save_attribute', { id, name, unit: dimension ? unit || 'm' : unit, position, values: parseValues(values), atSale, dimension }); editing = false; notice = 'common.saved'; await load(); }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
  async function remove(row: Attribute) {
    if (pending || !can('products.edit') || !window.confirm(t('products.deleteAttributeConfirm'))) return;
    pending = true; error = '';
    try { await execute('delete_attribute', { id: row.id }); notice = 'common.deleted'; await load(); }
    catch (cause) { error = errorMessage(cause); } finally { pending = false; }
  }
</script>

<section class="section">
  <header class="page-header"><h2>{t('products.attributes')}</h2>{#if can('products.edit')}<button disabled={pending} onclick={() => edit()}><Plus size={18} />{t('products.newAttribute')}</button>{/if}</header>
  <p class="field-help">{t('products.attributesHelp')}</p>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}{#if notice}<p class="alert success" role="status">{t(notice)}</p>{/if}
  {#if editing && can('products.edit')}<form onsubmit={save}><fieldset disabled={pending}>
    <div class="form-grid">
      <label class="field">{t('common.name')}<input bind:value={name} maxlength={100} required placeholder="Epaisseur" /></label>
      {#if dimension}<label class="field">{t('products.attributeUnit')}<select value={unit || 'm'} onchange={(event) => changeUnit(event.currentTarget.value)}>{#each !unit || SIZE_UNITS.includes(unit) ? SIZE_UNITS : [unit, ...SIZE_UNITS] as option}<option value={option}>{option}</option>{/each}</select><span class="field-help">{t('products.unitChangeHelp')}</span></label>
      {:else}<label class="field">{t('products.attributeUnit')}<input bind:value={unit} maxlength={16} placeholder="mm" /></label>{/if}
    </div>
    <label class="field">{t('products.attributeValues')}<textarea bind:value={values} rows="2" placeholder="2.5, 5, 12, 14, 17"></textarea><span class="field-help">{t('products.attributeValuesHelp')}</span></label>
    <label class="field">{t('products.attributeDimension')}<select bind:value={dimension}><option value="">{t('common.none')}</option>{#each DIMENSIONS as size}<option value={size}>{t(`products.${size}`)}</option>{/each}</select><span class="field-help">{t('products.attributeDimensionHelp')}</span></label>
    <label class="checkbox"><input type="checkbox" bind:checked={atSale} />{t('products.atSale')}</label>
    <p class="field-help">{t('products.atSaleHelp')}</p>
    <div class="toolbar"><button type="submit"><Save size={16} />{t(pending ? 'common.saving' : 'common.save')}</button><button type="button" onclick={() => editing = false}>{t('common.cancel')}</button></div>
  </fieldset></form>{/if}
  <div class="toolbar"><input class="search" aria-label={t('common.search')} placeholder={t('common.search')} bind:value={query} /><button class="icon-button" title={t('common.refresh')} aria-label={t('common.refresh')} disabled={loading || pending} onclick={() => void load()}><RefreshCw size={18} /></button></div>
  {#if loading}<p role="status">{t('common.loading')}</p>{:else}
    <div class="table-wrap"><table><thead><tr><th>{t('common.name')}</th><th>{t('products.attributeUnit')}</th><th>{t('products.attributeValues')}</th><th>{t('common.actions')}</th></tr></thead><tbody>
      {#each filtered as row (row.id)}<tr><td><strong>{row.name}</strong>{#if row.atSale} <span class="badge">{t('products.atSale')}</span>{/if}{#if row.dimension}<div class="field-help">{t(`products.${row.dimension}`)}</div>{/if}</td><td>{row.unit}</td><td><div class="chips">{#each row.values as value}<span class="badge">{value}{row.unit}</span>{/each}</div></td><td><div class="actions">{#if can('products.edit')}<button class="row-action" aria-label={`${t('common.edit')} ${row.name}`} disabled={pending} onclick={() => edit(row)}><Pencil size={16} />{t('common.edit')}</button><button class="row-action danger-action danger" aria-label={`${t('common.delete')} ${row.name}`} disabled={pending} onclick={() => void remove(row)}><Trash2 size={16} />{t('common.delete')}</button>{/if}</div></td></tr>
      {:else}<tr><td colspan="4" class="empty-state">{t('common.empty')}</td></tr>{/each}
    </tbody></table></div>
  {/if}
</section>

<style>
  .chips { display: flex; flex-wrap: wrap; gap: .3rem; }
</style>
