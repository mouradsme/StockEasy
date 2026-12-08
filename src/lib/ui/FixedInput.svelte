<script lang="ts">
  import { fixed } from '../money';
  import { t } from '../i18n.svelte';
  import { parseInput, type FixedInputProps } from './fixed';

  let { value = $bindable(0), decimals = 2, min = 0, max, label, id, required = true, onchange, ...attributes }: FixedInputProps = $props();
  const generatedId = $props.id();
  const inputId = $derived(id ?? generatedId);
  let text = $state('');
  let touched = $state(false);
  let input: HTMLInputElement;
  let lastValue: number | undefined;
  let lastDecimals: number | undefined;
  const messageKey = $derived(decimals === 3 ? 'errors.invalidQuantity' : 'errors.invalidAmount');
  const invalid = $derived.by(() => {
    if (!text && !required) return false;
    try { parseInput(text, decimals, min, max); return false; } catch { return true; }
  });

  $effect(() => {
    if (value !== lastValue || decimals !== lastDecimals) {
      lastValue = value;
      lastDecimals = decimals;
      text = fixed(value, decimals);
    }
  });
  $effect(() => { input?.setCustomValidity(invalid ? t(messageKey) : ''); });

  function changed(event: Event) {
    text = (event.currentTarget as HTMLInputElement).value;
    touched = true;
    try {
      const parsed = parseInput(text, decimals, min, max);
      lastValue = parsed;
      value = parsed;
      onchange?.(parsed);
    } catch { return; }
  }

  function blurred() {
    touched = true;
    if (!invalid) text = fixed(value, decimals);
  }
</script>

<div class="field">
  {#if label}<label for={inputId}>{label}</label>{/if}
  <input {...attributes} id={inputId} bind:this={input} type="text" inputmode="decimal" dir="ltr" {required}
    aria-label={attributes['aria-label'] ?? label}
    aria-invalid={touched && invalid} aria-describedby={touched && invalid ? `${inputId}-error` : attributes['aria-describedby']}
    value={text} oninput={changed} onblur={blurred} />
  {#if touched && invalid}<span id={`${inputId}-error`} class="field-error">{t(messageKey)}</span>{/if}
</div>