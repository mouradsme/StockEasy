<script lang="ts">
  import { Check, Calculator } from 'lucide-svelte';
  import { t } from '../../lib/i18n.svelte';
  import { quantity } from '../../lib/format';
  import { formulaQuantity, readNumber } from '../../lib/catalog/formula';
  import { formulaDetail, formulaInputs, type Attribute, type FormulaInput } from '../../lib/catalog/catalog';
  import Dialog from '../../lib/ui/Dialog.svelte';

  /**
   * Asks the pieces sold (and any size the product does not store) and computes the billed quantity
   * with the category's formula, for example 462 pieces of 4.50 m = 2079 m.
   */
  let { open = $bindable(false), product, formula, attributes, onconfirm }: {
    open?: boolean;
    product: { name: string; unit: string; attributes?: { attributeId: number; value: string }[] } | null;
    formula: string;
    attributes: Attribute[];
    onconfirm: (computed: { qty: number; detail: string }) => void;
  } = $props();
  const uid = $props.id();
  let inputs = $state<FormulaInput[]>([]);
  let error = $state('');
  $effect(() => {
    if (open && product) { inputs = formulaInputs(formula, product, attributes); error = ''; }
  });
  const result = $derived.by(() => {
    if (inputs.some(input => !input.value.trim())) return null;
    const values = Object.fromEntries(inputs.map(input => [input.key, readNumber(input.value)]));
    if (Object.values(values).some(value => Number.isNaN(value))) return { qty: 0, error: 'errors.formulaValue' };
    try { return { qty: formulaQuantity(formula, values), error: '' }; }
    catch (cause) { return { qty: 0, error: cause instanceof Error ? cause.message : 'errors.formulaValue' }; }
  });
  function submit(event: SubmitEvent) {
    event.preventDefault();
    if (!result || result.error) { error = t(result?.error ?? 'errors.formulaValue'); return; }
    onconfirm({ qty: result.qty, detail: formulaDetail(inputs) });
    open = false;
  }
</script>

<Dialog bind:open title={product?.name ?? ''}>
  <form onsubmit={submit} class="formula-form">
    <p class="field-help"><Calculator size={15} /> {t('products.formulaSale')} <code>{formula}</code></p>
    {#each inputs as input, index (input.key)}
      {#if input.fixed}
        <div class="fixed-value"><span>{input.label}</span><strong>{input.value}{input.unit}</strong></div>
      {:else}
        <label class="field" for={`${uid}-${input.key}`}>{input.key === 'pieces' ? t('products.pieces') : input.label}{input.unit ? ` (${input.unit})` : ''}
          <input id={`${uid}-${input.key}`} bind:value={inputs[index].value} inputmode="decimal" required autocomplete="off" />
        </label>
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
