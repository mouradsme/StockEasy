<script lang="ts">
  import type { Snippet } from 'svelte';
  import { t } from '../i18n.svelte';
  // A large on/off row: the whole row is the target, and the state is spelled out ("Yes"/"No"), not only shown by colour.
  let { label, help = '', checked = $bindable(false), disabled = false, onchange, icon }: { label: string; help?: string; checked?: boolean; disabled?: boolean; onchange?: (value: boolean) => void; icon?: Snippet } = $props();
  const uid = $props.id();
</script>

<label class="toggle-row" class:on={checked} class:disabled>
  {#if icon}<span class="toggle-icon" aria-hidden="true">{@render icon()}</span>{/if}
  <span class="toggle-text"><span class="toggle-label" id={`${uid}-label`}>{label}</span>{#if help}<span class="toggle-help" id={`${uid}-help`}>{help}</span>{/if}</span>
  <span class="toggle-state" aria-hidden="true">{t(checked ? 'common.yes' : 'common.no')}</span>
  <input type="checkbox" role="switch" class="switch" bind:checked {disabled} aria-labelledby={`${uid}-label`} aria-describedby={help ? `${uid}-help` : undefined} onchange={() => onchange?.(checked)} />
</label>
