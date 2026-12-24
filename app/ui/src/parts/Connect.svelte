<script lang="ts">
  import { app } from '../lib/store.svelte';
  let { first = false }: { first?: boolean } = $props();
  const kinds = [
    { id: 'go', name: 'OpenCode Go', about: 'The monthly plan' },
    { id: 'zen', name: 'OpenCode pay as you go', about: 'Charged to your balance' },
    { id: 'deepseek', name: 'DeepSeek', about: 'A key from DeepSeek itself' },
    { id: 'custom', name: 'Other', about: 'Any server that speaks the OpenAI chat format' },
  ];
  let key = $state('');
  let state_ = $state<'' | 'busy' | 'ok' | 'bad'>('');
  let said = $state('');
  const opencode = $derived(['go', 'zen'].includes(app.settings.provider));
  async function connect() {
    state_ = 'busy';
    await app.save();
    if (key.trim()) await app.do('set_key', { key });
    key = '';
    await app.loadModels();
    try {
      const { invoke } = await import('@tauri-apps/api/core');
      said = `${await invoke('test_connection')} answered. You're connected.`;
      state_ = 'ok';
      app.hasKey = true;
    } catch (e) {
      said = String(e);
      state_ = 'bad';
      if (!first) app.hasKey = (await app.do<any>('boot'))?.has_key ?? false;
    }
  }
</script>

<div class="kinds" role="radiogroup" aria-label="Account">
  {#each kinds as k}
    <button role="radio" aria-checked={app.settings.provider === k.id} class:on={app.settings.provider === k.id} onclick={() => ((app.settings.provider = k.id), (state_ = ''), app.save())}><i></i><span><b>{k.name}</b><small>{k.about}</small></span></button>
  {/each}
</div>
{#if app.settings.provider === 'custom'}
  <label>Server address<input class="field" bind:value={app.settings.custom_url} placeholder="http://localhost:1234/v1" spellcheck="false" /></label>
{/if}
<form onsubmit={(e) => (e.preventDefault(), connect())}>
  <label>API key
    <span class="line"><input class="field" type="password" bind:value={key} placeholder={app.hasKey ? 'Saved. Paste a new one to replace it' : 'Paste your key'} autocomplete="off" spellcheck="false" />
    <button class="btn main" disabled={state_ === 'busy' || (!key.trim() && !app.hasKey)}>{state_ === 'busy' ? 'Checking' : app.hasKey && !key.trim() ? 'Test' : 'Connect'}</button></span>
  </label>
</form>
{#if state_ === 'ok' || state_ === 'bad'}<p class={state_} role="status">{said}</p>{/if}
<p class="hint">
  {#if opencode}<button onclick={() => app.do('open_link', { url: 'https://opencode.ai/console' })}>Create a key in the OpenCode Console</button>, under API keys. DeepSeek also needs the Global region there, in Settings, Privacy.
  {:else if app.settings.provider === 'deepseek'}<button onclick={() => app.do('open_link', { url: 'https://platform.deepseek.com/api_keys' })}>Create a key at DeepSeek</button>.{/if}
  The key is stored in Windows Credential Manager on this computer.
</p>

<style>
  .kinds { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin-bottom: 16px; }
  .kinds button { display: flex; gap: 11px; padding: 10px 13px; border: 1px solid var(--line-strong); border-radius: var(--radius); align-items: baseline; }
  .kinds button:hover { background: var(--hover); }
  .kinds .on { border-color: var(--text); }
  i { width: 12px; height: 12px; border-radius: 50%; border: 1.5px solid var(--faint); flex: none; position: relative; top: 1px; }
  .on i { border: 4px solid var(--text); }
  b { font-weight: 600; display: block; } small { color: var(--faint); font-size: 0.93em; }
  label { display: block; font-weight: 550; margin-bottom: 12px; } label .field { font-weight: 400; margin-top: 6px; }
  .line { display: flex; gap: 8px; align-items: flex-end; } .line .btn { height: 34px; }
  p { margin: 0 0 10px; overflow-wrap: anywhere; } .bad { color: var(--danger); } .ok { color: var(--add); }
  .hint { color: var(--faint); } .hint button { text-decoration: underline; text-underline-offset: 3px; color: var(--soft); } .hint button:hover { color: var(--text); }
  @media (max-width: 620px) { .kinds { grid-template-columns: 1fr; } }
</style>
