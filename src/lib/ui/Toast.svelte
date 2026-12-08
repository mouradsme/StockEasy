<script lang="ts">
  import { CheckCircle2, CircleAlert, Info, X } from 'lucide-svelte';
  import { hasTranslation, t } from '../i18n.svelte';
  import { dismissToast, toasts } from './toast.svelte.ts';
</script>

<div class="toast-region" aria-live="polite" aria-relevant="additions text">
  {#each toasts.items as item (item.id)}
    <div class={`toast ${item.kind}`} role={item.kind === 'error' ? 'alert' : 'status'}>
      {#if item.kind === 'success'}<CheckCircle2 size={20} aria-hidden="true" />
      {:else if item.kind === 'error' || item.kind === 'warning'}<CircleAlert size={20} aria-hidden="true" />
      {:else}<Info size={20} aria-hidden="true" />{/if}
      <span>{t(hasTranslation(item.key) ? item.key : 'errors.generic', item.params)}</span>
      <button type="button" class="icon-button ghost" aria-label={t('common.dismiss')} title={t('common.dismiss')} onclick={() => dismissToast(item.id)}><X size={16} /></button>
    </div>
  {/each}
</div>