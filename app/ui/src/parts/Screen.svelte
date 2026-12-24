<script lang="ts">
  import { app } from '../lib/store.svelte';
  import { onDestroy } from 'svelte';
  const s = $derived(app.now.screen);
  const id = app.meta!.id;
  app.do('watch_screen', { id, on: true });
  onDestroy(() => app.do('watch_screen', { id, on: false }));
</script>

<div class="view">
  {#if s.app}
    <div class="head">
      <div class="grow"><b class="cut">{s.title || s.app}</b><small>Ghost sees and uses only this window. Your mouse and keyboard stay yours.</small></div>
      <button class="btn small" onclick={() => app.do('release_screen', { id })}>Take it back</button>
    </div>
    {#if s.frame}<img src={s.frame} alt="The window the agent is using" draggable="false" />{:else}<p>Waiting for the first picture</p>{/if}
  {:else}
    <div class="empty"><p><b>No window in use</b>Ask Ghost to do something in an app. It asks you which window it may use, sees nothing else on your screen, and works there with its own cursor while you carry on with yours.<span>Ctrl+Alt+Esc stops it from anywhere.</span></p></div>
  {/if}
</div>

<style>
  .view { flex: 1; min-height: 0; overflow: auto; padding: 12px; }
  .head { display: flex; align-items: center; gap: 12px; margin-bottom: 11px; }
  .head b { display: block; font-weight: 600; } small { color: var(--faint); display: block; line-height: 1.4; }
  img { display: block; max-width: 100%; border: 1px solid var(--light-line); border-radius: var(--radius); }
  p { color: var(--faint); }
  .empty { height: 100%; display: grid; place-items: center; padding: 24px; }
  .empty p { max-width: 340px; margin: 0; text-wrap: pretty; } .empty b { display: block; color: var(--text); font-weight: 600; margin-bottom: 4px; } .empty span { display: block; margin-top: 10px; }
</style>
