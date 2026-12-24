<script lang="ts">
  import { app } from '../lib/store.svelte';
  import type { Changes } from '../lib/types';
  import { gaps } from '../lib/undo';
  let { entry, close }: { entry: string; close: () => void } = $props();
  let data = $state.raw<Changes | null>(null);
  let also = $state<string[]>([]);
  let busy = $state(false);
  $effect(() => { app.changes({ since: entry }).then((d) => (data = d)); });
  const clean = $derived(data?.files.filter((f) => !f.mixed) ?? []);
  const mixed = $derived(data?.files.filter((f) => f.mixed) ?? []);
  const paths = $derived([...clean.map((f) => f.path), ...also]);
  const notes = $derived(data ? gaps(data) : []);
  const show = (n: HTMLElement) => n.scrollIntoView({ block: 'nearest' });
  async function go(files: string[] | null) {
    busy = true;
    if (await app.rewind(entry, files && data ? { from: data.from, now: data.now, paths: files } : null)) close();
    else ((data = await app.changes({ since: entry })), (also = []));
    busy = false;
  }
</script>

<div class="back" use:show>
  <span>Go back to before this message?</span>
  {#if mixed.length}
    <div class="mixed">
      <p>{mixed.length === 1 ? 'This file holds' : 'These files hold'} other work too, so {mixed.length === 1 ? 'it stays' : 'they stay'} as {mixed.length === 1 ? 'it is' : 'they are'} unless you tick {mixed.length === 1 ? 'it' : 'them'}.</p>
      {#each mixed as f (f.path)}
        <label><input type="checkbox" value={f.path} bind:group={also} /><span class="mono">{f.path}</span><small>{f.mixed}</small></label>
      {/each}
    </div>
  {/if}
  {#each notes as n}<p class="gap">{n}</p>{/each}
  <div class="acts">
    {#if !data}<span class="wait">Checking which files changed</span>
    {:else if paths.length}<button class="btn small" disabled={busy} title={paths.slice(0, 30).join('\n')} onclick={() => go(paths)}>Restore {paths.length} file{paths.length === 1 ? '' : 's'} too</button>{/if}
    <button class="btn small" disabled={busy} onclick={() => go(null)}>Conversation only</button>
    <button class="btn small quiet" onclick={close}>Cancel</button>
  </div>
</div>

<style>
  .back { margin-top: 8px; color: var(--soft); display: grid; gap: 7px; }
  .acts { display: flex; flex-wrap: wrap; align-items: center; gap: 7px; }
  .mixed { border: 1px solid var(--line-strong); border-radius: 8px; padding: 8px 12px; max-height: 220px; overflow-y: auto; }
  p { margin: 0; }
  label { display: flex; flex-wrap: wrap; align-items: center; gap: 3px 9px; padding: 5px 0 0; color: var(--text); overflow-wrap: anywhere; }
  small, .gap, .wait { color: var(--faint); }
  input { accent-color: var(--light); }
</style>
