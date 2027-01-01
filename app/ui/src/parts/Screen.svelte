<script lang="ts">
  import { app } from '../lib/store.svelte';
  import { onDestroy } from 'svelte';
  import Icon from './Icon.svelte';
  const live = $derived(app.now);
  const id = app.meta!.id;
  let full = $state(false);
  /** The hidden window the user picked. Without one, Ghost's own is shown. */
  let picked = $state(0);
  const s = $derived(live.screen);
  // A window on the hidden screen can close by itself.
  const used = $derived(s.app && !(s.hidden && !live.windows.some((w) => w.id === s.window)) ? s.window : 0);
  const own = $derived(live.windows.find((w) => w.id === (picked || used)) ?? (used ? undefined : live.windows[0]));
  $effect(() => {
    if (picked && !live.windows.some((w) => w.id === picked)) picked = 0;
  });
  $effect(() => {
    app.do('watch_screen', { id, on: true, window: own && own.id !== used ? own.id : null });
  });
  onDestroy(() => app.do('watch_screen', { id, on: false }));
  const pick = (w: number) => ((picked = w), (live.screen.frame = ''));
</script>

<div class="view">
  {#if live.windows.length > 1 || (live.windows.length && used && !s.hidden)}
    <div class="all" role="group" aria-label="Windows">
      {#if used && !s.hidden}<button class="btn small" class:on={!own} aria-pressed={!own} title={s.title} onclick={() => pick(0)}><span class="cut">{s.title || s.app}</span></button>{/if}
      {#each live.windows.toSorted((a, b) => a.id - b.id) as w (w.id)}<button class="btn small" class:on={own?.id === w.id} aria-pressed={own?.id === w.id} title={w.title} onclick={() => pick(w.id)}><span class="cut">{w.title || w.app}</span></button>{/each}
    </div>
  {/if}
  {#if own || used}
    <div class="head">
      <div class="grow"><b class="cut">{own ? own.title || own.app : s.title || s.app}</b></div>
      {#if s.frame}<button class="icon" class:on={full} title={full ? 'Fit to the pane' : 'Actual size'} aria-label="Actual size" aria-pressed={full} onclick={() => (full = !full)}><Icon name="max" size={14} /></button>
        <button class="icon" title="Put a picture into the message" aria-label="Put a picture into the message" onclick={() => (app.draft = { text: '', images: [{ src: s.frame! }] })}><Icon name="image" size={14} /></button>{/if}
      {#if own}
        <button class="btn small" title="Puts the request into the message box" onclick={() => (app.draft = { text: `Open ${own.title || own.app} on my screen, so I can use it myself.` })}>I want to use it</button>
        <button class="btn small quiet" onclick={() => app.do('close_hidden', { window: own.id })}>Close it</button>
      {:else}<button class="btn small" onclick={() => app.do('release_screen', { id })}>Take it back</button>{/if}
      <small>{own ? 'On Ghost’s own screen. It stays out of your way.' : 'Ghost sees and uses only this window. Your mouse and keyboard stay yours.'}</small>
    </div>
    {#if s.frame}<div class="pic" class:full><img src={s.frame} alt={own ? 'A window on Ghost’s own screen' : 'The window the agent is using'} draggable="false" /></div>{:else}<p>Waiting for the first picture</p>{/if}
  {:else}
    <div class="empty"><p><b>No window in use</b>Programs that Ghost starts open on a screen of its own, and you can watch them here. For a window on your screen it asks first, sees nothing else, and works there with its own cursor while you carry on with yours.<span>Ctrl+Alt+Esc stops it from anywhere.</span></p></div>
  {/if}
</div>

<style>
  .view { flex: 1; min-height: 0; overflow: auto; padding: 12px; }
  .all { display: flex; flex-wrap: wrap; gap: 6px; margin-bottom: 12px; }
  .all .btn { max-width: 200px; min-width: 0; color: var(--soft); } .all .on { color: var(--text); border-color: var(--light-line); background: var(--light-wash); }
  .head { display: flex; flex-wrap: wrap; align-items: center; gap: 4px; margin-bottom: 11px; }
  .head .grow { margin-right: 8px; min-width: 0; flex: 1 1 0; } .head .btn { margin-left: 6px; flex: none; }
  .head b { display: block; font-weight: 600; } small { color: var(--faint); flex: 1 0 100%; line-height: 1.4; }
  img { display: block; max-width: 100%; border: 1px solid var(--light-line); border-radius: var(--radius); }
  .full { overflow: auto; border-radius: var(--radius); } .full img { max-width: none; }
  p { color: var(--faint); }
  .empty { height: 100%; display: grid; place-items: center; padding: 24px; }
  .empty p { max-width: 340px; margin: 0; text-wrap: pretty; } .empty b { display: block; color: var(--text); font-weight: 600; margin-bottom: 4px; } .empty span { display: block; margin-top: 10px; }
</style>
