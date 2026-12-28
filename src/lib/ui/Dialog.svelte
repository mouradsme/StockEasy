<script lang="ts">
  import type { Snippet } from 'svelte';
  import { X } from 'lucide-svelte';
  import { t } from '../i18n.svelte';
  import { firstField, focusField, formKeys } from './keyboard';

  let { open = $bindable(false), title, children, footer, wide = false, busy = false, onclose }: {
    open?: boolean;
    title: string;
    children: Snippet;
    footer?: Snippet;
    wide?: boolean;
    busy?: boolean;
    onclose?: () => void;
  } = $props();
  const dialogId = $props.id();
  const headingId = `${dialogId}-title`;
  let element: HTMLDialogElement;

  $effect(() => {
    if (!element) return;
    if (open && !element.open) {
      element.showModal();
      // The first field is ready to type in; a dialog without fields keeps the browser's own choice.
      setTimeout(() => { if (element.open) focusField(firstField(element)); });
    }
    else if (!open && element.open) element.close();
  });

  function closed() { open = false; onclose?.(); }
</script>

<dialog bind:this={element} use:formKeys class="dialog" class:wide aria-labelledby={headingId} aria-busy={busy} onclose={closed} oncancel={event => { if (busy) event.preventDefault(); }}>
  <header class="dialog-header">
    <h2 id={headingId}>{title}</h2>
    <button type="button" class="icon-button ghost" aria-label={t('common.close')} title={t('common.close')} disabled={busy} onclick={() => element.close()}><X size={18} /></button>
  </header>
  <div class="dialog-body">{@render children()}</div>
  {#if footer}<footer class="dialog-footer">{@render footer()}</footer>{/if}
</dialog>