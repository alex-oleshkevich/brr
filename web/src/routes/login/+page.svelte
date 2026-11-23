<script lang="ts">
  import { onMount } from 'svelte';
  import { page } from '$app/state';
  import { safeNext } from '$lib/login';
  import Button from '$lib/ui/Button.svelte';
  import Input from '$lib/ui/Input.svelte';

  const THEME_KEY = 'brr.theme';

  let key = $state('');
  let error = $state<string | null>(null);
  let busy = $state(false);

  // The shell skips its own theme setup here: it would call the API before there is a session.
  onMount(() => {
    const pref = localStorage.getItem(THEME_KEY);
    const dark = pref === 'dark' || (pref !== 'light' && matchMedia('(prefers-color-scheme: dark)').matches);
    document.documentElement.dataset.theme = dark ? 'dark' : 'light';
    document.title = 'Sign in · brr';
  });

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (busy) return;
    busy = true;
    error = null;
    try {
      const response = await fetch('/auth/login', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ key }),
      });
      if (response.status === 204) {
        location.assign(safeNext(page.url.searchParams.get('next')));
        return;
      }
      error = response.status === 401 ? 'Wrong operator key' : "Couldn't sign in. Try again.";
    } catch {
      error = "Couldn't reach the brr daemon.";
    }
    busy = false;
  }
</script>

<div class="login">
  <form onsubmit={submit}>
    <h1>Sign in to brr</h1>
    <Input label="Operator key" name="key" type="password" autocomplete="current-password" required bind:value={key} {error} />
    <Button variant="primary" type="submit" loading={busy}>Sign in</Button>
  </form>
</div>

<style>
  .login {
    display: grid;
    place-items: center;
    min-height: 80vh;
  }

  form {
    display: flex;
    flex-direction: column;
    gap: var(--space-4);
    width: min(360px, 100%);
  }
</style>
