<script lang="ts">
  // Theme and text size pickers shared by Preferences and the setup wizard. Both apply at once.
  import { Check } from 'lucide-svelte';
  import { t } from '../../lib/i18n.svelte';
  import { themes, theme, setTheme } from '../../lib/themes.svelte';
  import { textSizes, textSize, setTextSize } from '../../lib/textSize.svelte';
  let { part }: { part: 'theme' | 'size' } = $props();
  const uid = $props.id();
  function themeName(id: string, fallback: string) { return id === 'clair' ? t('settings.themeLight') : id === 'nuit' ? t('settings.themeDark') : id === 'bois' ? t('settings.themeWood') : fallback; }
</script>

{#if part === 'theme'}
  <div class="choice-grid" role="radiogroup" aria-label={t('settings.theme')}>
    {#each themes as item (item.id)}
      <label class="choice-card" class:selected={theme.id === item.id}>
        <input type="radio" name={`${uid}-theme`} value={item.id} checked={theme.id === item.id} onchange={() => setTheme(item.id)} />
        <span class="theme-swatch" data-swatch={item.id} aria-hidden="true"><span class="sw-side"></span><span class="sw-page"><span class="sw-card"></span><span class="sw-button"></span></span></span>
        <span>{themeName(item.id, item.name)}</span>
        <span class="choice-check" aria-hidden="true"><Check size={16} /></span>
      </label>
    {/each}
  </div>
{:else}
  <div class="choice-grid" role="radiogroup" aria-label={t('settings.textSize')}>
    {#each textSizes as size (size)}
      <label class="choice-card" class:selected={textSize.value === size}>
        <input type="radio" name={`${uid}-size`} value={size} checked={textSize.value === size} onchange={() => setTextSize(size)} />
        <span class="choice-row"><span class={`size-sample ${size}`} aria-hidden="true">Aa</span>{t(`settings.textSize_${size}`)}</span>
        <span class="choice-check" aria-hidden="true"><Check size={16} /></span>
      </label>
    {/each}
  </div>
{/if}
