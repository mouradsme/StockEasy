<script lang="ts">
  import { CalendarDays } from 'lucide-svelte';
  import { t } from '../i18n.svelte';
  import { fromDisplay, toDisplay } from '../dates';

  /**
   * A date field that always reads and writes DD/MM/YYYY, whatever the language of Windows.
   * `value` stays ISO (yyyy-mm-dd) like a native date input; the calendar button opens the system picker.
   */
  let { value = $bindable(''), min, max, required = false, disabled = false, id, onchange, ...rest }: {
    value?: string; min?: string; max?: string; required?: boolean; disabled?: boolean; id?: string; onchange?: () => void; 'aria-label'?: string;
  } = $props();
  let text = $state('');
  let lastValue: string | undefined;
  let input: HTMLInputElement;
  let picker: HTMLInputElement;
  let touched = $state(false);

  const parsed = $derived(fromDisplay(text));
  const problem = $derived(
    parsed === undefined ? 'common.dateFormatError'
      : parsed === null ? (required ? 'common.dateFormatError' : '')
      : (min && parsed < min) || (max && parsed > max) ? 'errors.invalidDate' : '',
  );

  $effect(() => { if (value !== lastValue) { lastValue = value; text = toDisplay(value); } });
  $effect(() => { input?.setCustomValidity(problem ? t(problem) : ''); });

  function commit(next: string) {
    if (next === value) return;
    if ((min && next && next < min) || (max && next && next > max)) return;
    lastValue = next; value = next; onchange?.();
  }
  function typed(event: Event) {
    text = (event.currentTarget as HTMLInputElement).value;
    const complete = fromDisplay(text, true);
    if (complete) commit(complete);
    else if (complete === null && !required) commit('');
  }
  function left() {
    touched = true;
    if (parsed) { commit(parsed); text = toDisplay(parsed); }
  }
  function open() {
    try { picker.showPicker(); } catch { picker.focus(); picker.click(); }
  }
</script>

<span class="date-input">
  <input {...rest} {id} bind:this={input} type="text" inputmode="numeric" dir="ltr" autocomplete="off" maxlength={10} {required} {disabled}
    placeholder={t('common.dateFormat')} value={text} aria-invalid={touched && !!problem} oninput={typed} onblur={left} />
  <button type="button" class="icon-button ghost" tabindex="-1" {disabled} title={t('common.pickDate')} aria-label={t('common.pickDate')} onclick={open}><CalendarDays size={17} /></button>
  <input bind:this={picker} class="picker" type="date" tabindex="-1" aria-hidden="true" value={value} {min} {max} {disabled}
    onchange={(event) => { const next = event.currentTarget.value; if (next) { commit(next); text = toDisplay(next); } }} />
</span>
{#if touched && problem}<span class="field-error date-error">{t(problem)}</span>{/if}

<style>
  .date-input { position: relative; display: flex; align-items: center; min-width: 9.5rem; }
  .date-input input[type='text'] { width: 100%; padding-inline-end: 2.4rem; font-variant-numeric: tabular-nums; }
  .date-input .icon-button { position: absolute; inset-inline-end: 3px; min-height: 0; height: calc(100% - 6px); padding-inline: .4rem; }
  .date-error { display: block; width: 0; min-width: 100%; }
  .picker { position: absolute; inset-inline-end: 0; bottom: 0; width: 1px; height: 1px; opacity: 0; pointer-events: none; border: 0; padding: 0; }
</style>
