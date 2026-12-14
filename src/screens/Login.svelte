<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { LogIn } from 'lucide-svelte';
  import { execute } from '../lib/api';
  import { login } from '../lib/session.svelte';
  import { t } from '../lib/i18n.svelte';
  import { errorMessage } from '../lib/errors';
  interface Account { username: string; displayName: string }
  const LAST = 'stockeasy.lastUser';
  const uid = $props.id();
  let accounts = $state<Account[] | null>(null);
  let username = $state('');
  let password = $state('');
  let busy = $state(false);
  let error = $state('');
  let passwordField = $state<HTMLInputElement>();

  onMount(async () => {
    try {
      const list = await execute<Account[]>('list_login_users');
      let last = '';
      try { last = localStorage.getItem(LAST) ?? ''; } catch {}
      // Preselect the last person who signed in here, or the only account.
      username = list.find(account => account.username === last)?.username ?? (list.length === 1 ? list[0].username : '');
      accounts = list;
      if (username) { await tick(); passwordField?.focus(); }
    } catch { accounts = []; } // fall back to typing the username
  });
  function label(account: Account) { return account.displayName && account.displayName.toLocaleLowerCase() !== account.username.toLocaleLowerCase() ? `${account.displayName} (${account.username})` : account.username; }
  async function submit(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true; error = '';
    try {
      await login(username, password);
      try { localStorage.setItem(LAST, username); } catch {}
      password = '';
    } catch (cause) { error = errorMessage(cause); }
    finally { busy = false; }
  }
</script>

<h1>{t('login.title')}</h1>
<form onsubmit={submit} class="auth-form">
  {#if accounts === null}<p role="status">{t('common.loading')}</p>
  {:else if accounts.length}
    <div class="field"><label for={`${uid}-user`}>{t('login.username')}</label><select id={`${uid}-user`} bind:value={username} required autocomplete="username" onchange={() => passwordField?.focus()}>
      <option value="" disabled>{t('login.chooseUser')}</option>
      {#each accounts as account (account.username)}<option value={account.username}>{label(account)}</option>{/each}
    </select></div>
  {:else}
    <label class="field">{t('login.username')}<input bind:value={username} required autocomplete="username"/></label>
  {/if}
  <label class="field">{t('login.password')}<input bind:this={passwordField} bind:value={password} type="password" required autocomplete="current-password"/></label>
  {#if error}<p class="alert error" role="alert">{error}</p>{/if}
  <button type="submit" disabled={busy || accounts === null}><LogIn size={18}/>{t(busy ? 'common.loading' : 'login.submit')}</button>
</form>
