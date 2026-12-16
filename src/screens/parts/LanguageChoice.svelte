<script lang="ts">
  // Language cards: a click switches the app and saves it on the person's account.
  import { Check } from 'lucide-svelte';
  import { execute } from '../../lib/api';
  import { errorMessage } from '../../lib/errors';
  import { t, languages, locale, setLanguage } from '../../lib/i18n.svelte';
  import { session } from '../../lib/session.svelte';
  let { onerror }: { onerror?: (message: string) => void } = $props();
  const uid = $props.id();
  let pending = $state(false);
  async function choose(code: string) {
    if (pending || code === locale.code) return;
    pending = true;
    const previous = locale.code;
    setLanguage(code);
    try { await execute('set_own_language', { language: code }); if (session.user) session.user.language = code; }
    catch (cause) { setLanguage(previous); onerror?.(errorMessage(cause)); }
    finally { pending = false; }
  }
</script>

<div class="choice-grid" role="radiogroup" aria-label={t('settings.language')}>
  {#each languages as item (item.code)}
    <label class="choice-card" class:selected={locale.code === item.code}>
      <input type="radio" name={`${uid}-language`} value={item.code} checked={locale.code === item.code} disabled={pending} onchange={() => void choose(item.code)} />
      <span class="language-name" lang={item.code} dir={item.code === 'ar' ? 'rtl' : 'ltr'}>{item.name}</span>
      <span class="choice-check" aria-hidden="true"><Check size={16} /></span>
    </label>
  {/each}
</div>

<style>
  .language-name { font-size: 1.15rem; padding: .4rem 0; }
</style>
