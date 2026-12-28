<script lang="ts">
  import { Check, Calculator } from 'lucide-svelte';
  import { t } from '../../lib/i18n.svelte';
  import { quantity } from '../../lib/format';
  import { PIECES } from '../../lib/catalog/formula';
  import { formulaDetail, salePlan, saleQuantity, type Attribute, type CategoryInfo, type FormulaInput, type SalePlan } from '../../lib/catalog/catalog';
  import Dialog from '../../lib/ui/Dialog.svelte';

  /**
   * Asks the pieces sold, any size the product does not store and its counter attributes, and computes the billed
   * quantity, for example 462 pieces of 4.50 m = 2079 m.
   */
  let { open = $bindable(false), product, categories, attributes, onconfirm }: {
    open?: boolean;
    product: { name: string; unit: string; categoryId?: number | null; attributes?: { attributeId: number; value: string }[] } | null;
    categories: CategoryInfo[];
    attributes: Attribute[];
    onconfirm: (computed: { qty: number; detail: string }) => void;
  } = $props();
  const uid = $props.id();
  let plan = $state<SalePlan | null>(null);
  let inputs = $state<FormulaInput[]>([]);
  let error = $state('');
  $effect(() => {
    if (open && product) { plan = salePlan(product, categories, attributes); inputs = plan ? plan.inputs.map(input => ({ ...input })) : []; error = ''; }
  });
  const result = $derived.by(() => {
    if (!plan || inputs.some(input => !input.value.trim())) return null;
    try { return { qty: saleQuantity(plan, inputs), error: '' }; }
    catch (cause) { return { qty: 0, error: cause instanceof Error ? cause.message : 'errors.formulaValue' }; }
  });
  const name = (input: FormulaInput) => input.key === PIECES ? t('products.pieces') : input.label || t(`products.${input.key}`);
  const computation = $derived(inputs.filter(input => !input.text).map(name).join(' × '));
  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!plan || !result || result.error) { error = t(result?.error || 'errors.formulaValue'); return; }
    onconfirm({ qty: result.qty, detail: formulaDetail(inputs, plan) });
    open = false;
  }
</script>

<Dialog bind:open title={product?.name ?? ''}>
  <form onsubmit={submit} class="formula-form">
    <p class="field-help"><Calculator size={15} /> {t('products.formulaSale')} <code>{Object.keys(plan?.factors ?? {}).length || !plan ? computation : plan.formula}</code></p>
    {#each inputs as input, index (input.key)}
      {#if input.fixed}
        <div class="fixed-value"><span>{name(input)}</span><strong>{input.value}{input.unit}</strong></div>
      {:else}
        <label class="field" for={`${uid}-${input.key}`}>{name(input)}{input.unit ? ` (${input.unit})` : ''}
          <input id={`${uid}-${input.key}`} bind:value={inputs[index].value} inputmode={input.text ? 'text' : 'decimal'} maxlength={100} list={input.options.length ? `${uid}-${input.key}-values` : undefined} required autocomplete="off" />
        </label>
        {#if input.options.length}<datalist id={`${uid}-${input.key}-values`}>{#each input.options as value}<option {value}></option>{/each}</datalist>{/if}
      {/if}
    {/each}
    <div class="formula-result" aria-live="polite">
      <span>{t('products.computedQty')}</span>
      <strong>{result && !result.error ? `${quantity(result.qty)} ${product?.unit ?? ''}` : '—'}</strong>
    </div>
    {#if error}<p class="alert error" role="alert">{error}</p>{/if}
    <footer class="dialog-footer">
      <button type="button" onclick={() => open = false}>{t('common.cancel')}</button>
      <button type="submit" class="primary" disabled={!result || !!result.error}><Check size={18} />{t('common.add')}</button>
    </footer>
  </form>
</Dialog>

<style>
  .formula-form { display: flex; flex-direction: column; gap: .75rem; min-width: min(360px, 80vw); }
  .formula-form code { font-size: .85rem; }
  .fixed-value, .formula-result { display: flex; justify-content: space-between; gap: 1rem; padding: .5rem .75rem; border-radius: var(--radius); background: var(--surface-alt); }
  .formula-result strong { font-size: 1.2rem; color: var(--primary); }
</style>
