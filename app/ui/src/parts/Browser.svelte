<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { app } from '../lib/store.svelte';
  import Icon from './Icon.svelte';
  import Mark from './Mark.svelte';
  import Menu from './Menu.svelte';
  const p = $derived(app.now.page);
  const id = app.meta!.id;
  let url = $state('');
  let typing = $state(false);
  let win = $state(false);
  let busy = $state(false);
  let img = $state<HTMLImageElement>();
  let size = $state({ w: 0, h: 0 });
  $effect(() => { if (!typing) url = p.url === 'about:blank' ? '' : p.url; });
  const k = $derived(size.w / p.width || 1);

  async function open(u: string) {
    busy = true;
    await app.do('browser_open', { id, url: u });
    busy = false;
  }
  const sizes: [string, string, number, number][] = [['Phone', '390 × 844', 390, 844], ['Tablet', '820 × 1180', 820, 1180], ['Laptop', '1280 × 800', 1280, 800], ['Large screen', '1920 × 1080', 1920, 1080]];
  let dark = $state(matchMedia('(prefers-color-scheme: dark)').matches);
  async function shape(w: number, h: number, d: boolean | null = null) {
    busy = true;
    await app.do('browser_size', { id, width: w, height: h, dark: d });
    if (d !== null) dark = d;
    busy = false;
  }
  /** Pages that run on this computer right now, to offer while no page is open. */
  let near = $state<{ url: string; title: string }[]>([]);
  $effect(() => {
    if (p.frame) return;
    const look = async () => (near = (await app.do<typeof near>('local_pages')) ?? []);
    look();
    const t = setInterval(look, 6000);
    return () => clearInterval(t);
  });
  let said = $state<string | null>(null);
  let talk = $state(false);
  $effect(() => {
    if (!talk || !p.frame) return;
    const look = async () => (said = await invoke<string>('browser_console', { id }).catch(String));
    look();
    const t = setInterval(look, 1500);
    return () => clearInterval(t);
  });
  const give = (text: string, src?: string) => (app.draft = { text, images: src ? [{ src }] : [] });
  const send = (event: any) => app.do('browser_input', { id, event });
  const at = (e: MouseEvent) => {
    const r = img!.getBoundingClientRect();
    return { x: ((e.clientX - r.left) / r.width) * p.width, y: ((e.clientY - r.top) / r.height) * p.height };
  };
  let wheel = 0, sum = 0;
  function roll(e: WheelEvent) {
    e.preventDefault();
    sum += e.deltaY;
    const pos = at(e);
    if (!wheel) wheel = window.setTimeout(() => { send({ kind: 'wheel', ...pos, dy: sum }); wheel = sum = 0; }, 50);
  }
  function key(e: KeyboardEvent) {
    if (e.ctrlKey && ['k', 'b', 'j', 'n', ','].includes(e.key)) return;
    if (e.ctrlKey && e.key === 'v') return;
    e.preventDefault();
    e.stopPropagation();
    if (e.key.length === 1 && !e.ctrlKey && !e.altKey) send({ kind: 'text', text: e.key });
    else if (!['Control', 'Shift', 'Alt', 'Meta'].includes(e.key)) send({ kind: 'key', key: (e.ctrlKey ? 'ctrl+' : '') + (e.shiftKey ? 'shift+' : '') + e.key.toLowerCase().replace('arrow', '') });
  }
  async function toggle() {
    win = !win;
    await app.do('browser_window', { on: win });
    if (win) app.say("The agent's browser is now a normal window. Sign in there, then press the button again.");
  }
</script>

<form class="nav" onsubmit={(e) => (e.preventDefault(), (typing = false), url.trim() && open(url.trim()))}>
  <button type="button" class="icon" aria-label="Back" onclick={() => open('back')}><Icon name="left" /></button>
  <button type="button" class="icon" aria-label="Forward" onclick={() => open('forward')}><Icon name="right" /></button>
  <button type="button" class="icon" aria-label="Reload" onclick={() => open('reload')}><Icon name="reload" size={15} /></button>
  <input class="field" bind:value={url} onfocus={(e) => ((typing = true), e.currentTarget.select())} onblur={() => (typing = false)} placeholder="Enter an address" spellcheck="false" aria-label="Address" />
  {#if p.frame}<Menu end cls="icon" label="Page size and more" items={[
    ...sizes.map(([name, about, w, h], i) => ({ name, about, on: p.width === w, head: i ? undefined : 'Show the page as on a', pick: () => shape(w, h) })),
    { name: dark ? 'Light colours' : 'Dark colours', head: 'Page', pick: () => shape(0, 0, !dark) },
    { name: talk ? 'Hide the console' : 'Show the console', pick: () => (talk = !talk) },
    { name: 'Put a picture into the message', pick: () => give('', p.frame) },
    { name: 'Open in your own browser', pick: () => app.do('open_link', { url: p.url }) },
  ]}><Icon name="dots" size={15} /></Menu>{/if}
  <button type="button" class="icon" class:on={win} title="Show this browser as a window, to sign in somewhere" aria-label="Show this browser as a window" onclick={toggle}><Icon name="window" size={15} /></button>
</form>
<div class="load" class:on={busy}></div>
<div class="view">
  {#if p.frame}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex, a11y_no_noninteractive_element_interactions -->
    <div class="page" style:max-width={p.width < 1000 ? p.width + 'px' : undefined} tabindex="0" role="application" aria-label="Page in the agent's browser" onkeydown={key} onpaste={(e) => send({ kind: 'text', text: e.clipboardData?.getData('text') ?? '' })} bind:clientWidth={size.w} bind:clientHeight={size.h}>
      <!-- svelte-ignore a11y_click_events_have_key_events -->
      <img bind:this={img} src={p.frame} alt={p.title} draggable="false" onclick={(e) => send({ kind: 'click', ...at(e) })} onwheel={roll} />
      {#if p.x >= 0 && app.now.running}
        <span class="cur" style:transform="translate({p.x * k - 3}px, {p.y * k - 3}px)">{#key p.press}{#if p.press}<i></i>{/if}{/key}<Mark size={24} glow /></span>
      {/if}
    </div>
    <p class="title cut">{p.title}</p>
  {:else}
    <div class="empty"><p><b>{busy ? 'Opening the page' : 'The agent’s own browser'}</b>Pages it opens appear here while it works. You can click and type in them too, for example to sign in. It is separate from your browser and has none of your accounts.
      {#if near.length}<span class="near"><b>Running on this computer</b>{#each near as n (n.url)}<button class="row" onclick={() => open(n.url)}><Icon name="globe" size={14} /><span class="grow cut">{n.title || 'Untitled page'}</span><small class="mono">{n.url.replace('http://', '')}</small></button>{/each}</span>{/if}</p></div>
  {/if}
</div>
{#if talk && p.frame}
  <div class="talk"><div class="line"><b class="grow">Console</b>
    <button class="btn small quiet" disabled={!said} onclick={() => give(`The console of ${p.url}:\n\`\`\`\n${(getSelection()?.toString().trim() || said!).slice(-6000)}\n\`\`\``)}>Give it to Ghost</button>
    <button class="icon" aria-label="Hide the console" onclick={() => (talk = false)}><Icon name="close" size={13} /></button></div>
    <pre class="select">{said ?? ''}</pre></div>
{/if}

<style>
  .load { height: 2px; margin-top: -2px; flex: none; overflow: hidden; position: relative; } .load.on::after { content: ''; position: absolute; inset: 0 60% 0 0; background: var(--light); animation: go 1s ease-in-out infinite; }
  @keyframes go { from { transform: translateX(-100%); } to { transform: translateX(250%); } }
  @media (prefers-reduced-motion: reduce) { .load.on::after { animation: none; inset: 0; } }
  .talk { flex: none; height: 34%; min-height: 110px; display: flex; flex-direction: column; border-top: 1px solid var(--line-strong); }
  .line { display: flex; align-items: center; padding: 5px 9px 3px 14px; } .line b { font-weight: 600; }
  .talk pre { flex: 1; overflow: auto; margin: 0; padding: 2px 14px 12px; font: 0.84em/1.6 var(--mono); color: var(--soft); white-space: pre-wrap; overflow-wrap: anywhere; }
  .near { display: block; margin: 20px -9px 0; } .near b { padding: 0 9px; } .near .row { color: var(--text); }
  .nav { display: flex; align-items: center; gap: 2px; padding: 7px 10px; flex: none; }
  .nav .field { flex: 1; min-width: 0; height: 30px; margin: 0 6px; }
  .view { flex: 1; min-height: 0; overflow: auto; padding: 4px 12px 12px; }
  .page { position: relative; margin: 0 auto; border: 1px solid var(--line-strong); border-radius: var(--radius); overflow: hidden; background: #fff; }
  .page:focus-visible { outline: 2px solid var(--soft); }
  img { display: block; width: 100%; user-select: none; }
  .cur { position: absolute; left: 0; top: 0; pointer-events: none; transition: transform 0.32s cubic-bezier(0.3, 0.1, 0.2, 1); }
  .cur i { position: absolute; left: -9px; top: -9px; width: 26px; height: 26px; border-radius: 50%; border: 2px solid var(--light); animation: ring 0.5s ease-out forwards; }
  @keyframes ring { from { transform: scale(0.2); } to { transform: scale(1.5); opacity: 0; } }
  .title { margin: 7px 2px 0; color: var(--faint); font-size: 0.93em; }
  .empty { height: 100%; display: grid; place-items: center; padding: 24px; }
  .empty p { max-width: 340px; color: var(--faint); margin: 0; text-wrap: pretty; } .empty b { display: block; color: var(--text); font-weight: 600; margin-bottom: 4px; }
</style>
