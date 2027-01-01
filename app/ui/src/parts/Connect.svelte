<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { app } from '../lib/store.svelte';
  import type { Service } from '../lib/types';
  import Icon from './Icon.svelte';
  let { first = false }: { first?: boolean } = $props();
  /** The most asked for. The others appear on request. */
  const top = ['go', 'anthropic', 'openai', 'google', 'openrouter', 'deepseek', 'ollama', 'lmstudio'];
  const own: Service = { id: '', name: '', about: 'Any server that speaks the format of OpenAI or Anthropic', url: '', api: 'chat', keys: '', keyless: false, connected: false, own: true };
  const apis: [Service['api'], string][] = [['chat', 'OpenAI chat'], ['responses', 'OpenAI Responses'], ['messages', 'Anthropic']];
  let all = $state(false);
  let find = $state('');
  let open = $state<Service | null>(null);
  let key = $state('');
  let elsewhere = $state(false);
  let busy = $state(false);
  let said = $state<{ ok: boolean; text: string } | null>(null);
  $effect(() => void app.loadServices());
  const connected = $derived(app.services.filter((s) => s.connected).sort((a, b) => +a.own - +b.own));
  const offered = $derived.by(() => {
    const rest = app.services.filter((s) => !s.connected);
    const q = find.trim().toLowerCase();
    if (q) return rest.filter((s) => (s.name + s.about + s.id).toLowerCase().includes(q));
    return all ? rest : top.flatMap((id) => rest.find((s) => s.id === id) ?? []);
  });
  const opencode = $derived(!!open && ['go', 'zen'].includes(open.id));

  // ---- Ghost Pro: included AI, one bill. Plans open in the plans dialog; a second computer joins with a code.
  const pro = $derived(app.services.find((s) => s.id === 'ghostpro' && s.connected) ?? null);
  /** The signed-in Pro account, when there is one: its plan is linked to the account, not to a key. */
  const account = $derived(app.acct);
  // Asked again after the plans dialog closes or a service comes and goes, so the card below follows the account.
  $effect(() => {
    void app.plans;
    void app.services.map((s) => `${s.id}:${s.connected}`).join(',');
    void app.loadAccount();
  });
  async function signOutPro() {
    await app.signOutAccount();
    show(null);
    said = { ok: true, text: 'Signed out. Ghost Pro is no longer connected on this computer.' };
  }
  let pairOpen = $state(false);
  let proErr = $state('');
  let proBusy = $state(false);
  let pairIn = $state('');
  let proNote = $state('');
  async function proPair() {
    if (!pairIn.trim()) return;
    proBusy = true;
    proErr = '';
    try {
      await invoke('pro_pair_redeem', { code: pairIn.trim() });
      await app.reload();
      pairIn = '';
      pairOpen = false;
      said = { ok: true, text: 'This computer is connected to your Ghost Pro plan.' };
    } catch (x) {
      proErr = String(x);
    }
    proBusy = false;
  }
  async function proManage() {
    proNote = '';
    try {
      const url = await invoke<string>('pro_portal', { tier: null });
      void invoke('open_link', { url });
    } catch (x) {
      proNote = String(x);
    }
  }

  function show(s: Service | null) {
    open = s && { ...s };
    key = '';
    said = null;
    elsewhere = false;
    proNote = '';
  }
  async function connect(e: Event) {
    e.preventDefault();
    if (!open || busy) return;
    busy = true;
    said = null;
    try {
      const { connected: _, own: __, ...service } = $state.snapshot(open);
      if (!service.name.trim()) service.name = 'My server';
      const name = await invoke<string>('connect', { service, key });
      const mine = open.name || service.name;
      await app.reload();
      show(null);
      find = '';
      said = { ok: true, text: `${name} answered. ${mine} is connected.` };
    } catch (x) {
      said = { ok: false, text: String(x) };
    }
    busy = false;
  }
  async function disconnect() {
    await app.do('disconnect', { id: open!.id });
    await app.reload();
    show(null);
  }
  const grab = (n: HTMLElement, later = false) => void (later || n.focus());
</script>

{#if open}
  <form onsubmit={connect}>
    <button type="button" class="back" onclick={() => show(null)}><Icon name="left" size={14} />{open.name && open.id ? open.name : 'Another server'}</button>
    {#if !open.id || open.own}
      <label>Name<input class="field" bind:value={open.name} maxlength="40" placeholder="My server" spellcheck="false" use:grab /></label>
    {/if}
    {#if !open.id || open.own || open.keyless || elsewhere}
      <label>Address<input class="field mono" bind:value={open.url} placeholder="http://localhost:1234/v1" spellcheck="false" autocomplete="off" /></label>
    {/if}
    {#if !open.id || open.own}
      <div class="lab">It speaks the format of</div>
      <div class="seg">{#each apis as [id, name]}<button type="button" class:on={open.api === id} aria-pressed={open.api === id} onclick={() => (open!.api = id)}>{name}</button>{/each}</div>
      <button type="button" class="check" role="switch" aria-checked={!open.keyless} onclick={() => (open!.keyless = !open!.keyless)}><i class="sw" class:on={!open.keyless}></i>It asks for a key</button>
    {/if}
    {#if !open.keyless}
      <label>{open.id === 'ghostpro' ? 'Device key' : 'API key'}<input class="field" type="password" bind:value={key} placeholder={open.connected ? 'Saved. Paste a new one to replace it' : 'Paste your key'} autocomplete="off" spellcheck="false" use:grab={!open.id || open.own} /></label>
    {/if}
    {#if said && !said.ok}<p class="bad" role="status">{said.text}</p>{/if}
    {#if proNote}<p class="bad" role="status">{proNote}</p>{/if}
    <div class="line">
      <button class="btn main" disabled={busy || (!open.keyless && !key.trim() && !open.connected) || !open.url.trim()}>{busy ? 'Checking' : open.connected && !key.trim() ? 'Test' : 'Connect'}</button>
      {#if open.id === 'ghostpro' && open.connected}<button type="button" class="btn" onclick={proManage}>Manage subscription</button>{/if}
      {#if open.keys && open.id !== 'ghostpro'}<button type="button" class="btn" onclick={() => app.do('open_link', { url: open!.keys })}>Get a key</button>{/if}
      {#if open.id === 'ghostpro' && open.connected && account}<button type="button" class="btn" onclick={signOutPro}>Sign out</button>{/if}
      <span class="grow"></span>
      {#if open.connected && !(open.id === 'ghostpro' && account)}<button type="button" class="btn quiet danger" onclick={disconnect}>Disconnect</button>{/if}
    </div>
    <p class="hint">
      {#if open.id === 'ghostpro'}Ghost Pro runs on a monthly plan. The device key only works for your subscription; manage or cancel it any time with Manage subscription.
      {:else if opencode}DeepSeek also needs the Global region, in Settings, Privacy of the OpenCode Console. {/if}
      {#if open.id === 'ollama' || open.id === 'lmstudio'}Load a model that can use tools, and give it a context length of 64,000 tokens or more{open.id === 'ollama' ? ' (Settings, Context length, in Ollama)' : ''}. With less it forgets what it is doing. Nothing you send leaves your computer.
      {:else if open.id !== 'ghostpro' && open.keyless}Ghost checks it with one short request.
      {:else if open.id !== 'ghostpro'}Ghost checks it with one short request. The key is stored in Windows Credential Manager on this computer and only goes to this service.{/if}
      {#if open.id && open.id !== 'ghostpro' && !open.own && !open.keyless && !elsewhere}<button type="button" class="link" onclick={() => (elsewhere = true)}>Use another address</button>{/if}
    </p>
  </form>
{:else}
  {#if said}<p class={said.ok ? 'ok' : 'bad'} role="status">{said.text}</p>{/if}
  {#if !pro}
    <div class="procard">
      {#if pairOpen}
        <div class="prow"><b>Ghost Pro</b><span class="grow"></span><button type="button" class="link" onclick={() => { pairOpen = false; proErr = ''; }}>Back</button></div>
        <p class="pabout">On the computer that already has Ghost Pro, open Settings → Ghost Pro → <b>Add a device</b> and type the code it shows here.</p>
        <div class="pline"><input class="field mono" bind:value={pairIn} placeholder="XXXX-XXXX" maxlength="12" spellcheck="false" autocomplete="off" aria-label="Pairing code" autofocus /><button type="button" class="btn main" disabled={proBusy || !pairIn.trim()} onclick={proPair}>{proBusy ? 'Checking' : 'Connect'}</button></div>
        {#if proErr}<p class="bad" role="status">{proErr}</p>{/if}
      {:else}
        <div class="grow">
          <b>Ghost Pro</b>
          <small>{account ? `Signed in as ${account.user.username || account.user.name || account.user.email} · pick a plan for this computer` : 'Included AI from $20 a month · DeepSeek V4.1 Flash 1214 · free with your own key'}</small>
        </div>
        <div class="pacts">
          <button type="button" class="btn main" onclick={() => (app.plans = true)}>{account ? 'See plans' : 'Subscribe or sign in'}</button>
          <button type="button" class="link" onclick={() => { proErr = ''; pairIn = ''; pairOpen = true; }}>I use Pro on another device</button>
        </div>
      {/if}
    </div>
  {/if}
  {#if connected.length}
    <div class="mine">
      {#each connected as s (s.id)}
        <button class="row" onclick={() => show(s)}><i class="dot" class:off={!!s.trouble && !app.checking.includes(s.id)} class:wait={app.checking.includes(s.id)}></i><b>{s.name}</b><small class="grow cut" class:bad={!!s.trouble}>{s.trouble ? `${s.trouble}. Its models are from the last time` : s.keyless ? s.url : s.about}</small><Icon name="right" size={13} /></button>
      {/each}
    </div>
  {/if}
  <div class="head"><b>{first ? '' : connected.length ? 'Add another' : 'Choose where your models come from'}</b>
    {#if all}<input class="field" bind:value={find} placeholder="Find a service" spellcheck="false" use:grab />{/if}</div>
  <div class="kinds">
    {#each offered as s (s.id)}<button onclick={() => show(s)}><b>{s.name}</b><small>{s.about}</small></button>{/each}
    {#if all && (!find || !offered.length)}<button onclick={() => show(own)}><b>Another server</b><small>{own.about}</small></button>{/if}
  </div>
  {#if !all}<button class="btn quiet small" onclick={() => (all = true)}>Show all services</button>{/if}
{/if}

<style>
  .mine { border: 1px solid var(--line-strong); border-radius: var(--radius); overflow: hidden; margin-bottom: 18px; }
  .mine .row { width: 100%; border-radius: 0; padding: 0 12px; min-height: 42px; gap: 10px; } .mine .row + .row { border-top: 1px solid var(--line); } .mine :global(svg) { color: var(--faint); }
  .dot { width: 7px; height: 7px; border-radius: 50%; background: var(--add); flex: none; } .dot.off { background: var(--del); } .dot.wait { animation: wait 1s infinite alternate; } @keyframes wait { to { opacity: 0.25; } }
  .procard { border: 1px solid var(--line-strong); background: var(--raise, transparent); border-radius: var(--radius); padding: 12px 13px; margin-bottom: 14px; display: flex; gap: 12px; align-items: center; flex-wrap: wrap; }
  .procard .grow { min-width: 180px; } .procard b { display: block; font-weight: 600; } .procard small { display: block; color: var(--faint); font-size: 0.93em; }
  .pacts { display: flex; align-items: center; gap: 12px; flex-wrap: wrap; } .pacts .btn { width: auto; margin: 0; }
  .prow { display: flex; align-items: center; gap: 10px; width: 100%; } .pabout { width: 100%; margin: 0; color: var(--soft); }
  .pcode { width: 100%; text-align: center; font-size: 1.5em; letter-spacing: 0.14em; padding: 8px 0; border: 1px dashed var(--line-strong); border-radius: var(--radius); user-select: all; }
  .pline { display: flex; gap: 8px; width: 100%; align-items: center; } .pline .btn { width: auto; margin: 0; white-space: nowrap; }
  .head { display: flex; align-items: center; justify-content: space-between; gap: 14px; min-height: 20px; margin-bottom: 9px; } .head .field { width: 210px; }
  .kinds { display: grid; grid-template-columns: 1fr 1fr; gap: 8px; margin-bottom: 10px; }
  .kinds button { padding: 9px 13px; border: 1px solid var(--line-strong); border-radius: var(--radius); text-align: left; }
  .kinds button:hover { background: var(--hover); }
  b { font-weight: 600; } .kinds b { display: block; } small { color: var(--faint); font-size: 0.93em; }
  .back { display: flex; align-items: center; gap: 7px; margin: 0 0 15px -5px; padding: 3px 8px 3px 4px; border-radius: 7px; font-weight: 600; } .back:hover { background: var(--hover); }
  label, .lab { display: block; font-weight: 550; margin-bottom: 13px; } .lab { margin-bottom: 6px; } label .field { font-weight: 400; margin-top: 6px; }
  .seg { display: inline-flex; border: 1px solid var(--line-strong); border-radius: 7px; overflow: hidden; margin-bottom: 13px; } .seg button { height: 30px; padding: 0 12px; color: var(--soft); } .seg button + button { border-left: 1px solid var(--line); } .seg .on { background: var(--press); color: var(--text); font-weight: 550; }
  .check { display: flex; align-items: center; gap: 10px; margin-bottom: 14px; }
  .line { display: flex; gap: 8px; align-items: center; margin-bottom: 13px; flex-wrap: wrap; }
  p { margin: 0 0 12px; overflow-wrap: anywhere; } .bad { color: var(--danger); } .ok { color: var(--add); } .danger { color: var(--danger); }
  .hint { color: var(--faint); } .link { text-decoration: underline; text-underline-offset: 3px; color: var(--soft); } .link:hover { color: var(--text); }
  @media (max-width: 620px) { .kinds { grid-template-columns: 1fr; } }
</style>
