<script lang="ts">
  import { app, many } from '../lib/store.svelte';
  import { args, label } from '../lib/steps';
  import type { Call, Entry } from '../lib/types';
  import Icon from './Icon.svelte';
  import Pic from './Pic.svelte';
  const MOST = 30;
  interface Seen { path: string; icon: string; text: string; ts: number }

  /** The call a result belongs to is a few entries before it. */
  function call(i: number, id: string): Call | undefined {
    for (; i >= 0; i--) {
      const e = app.entries[i];
      if (e.type === 'assistant') return e.calls.find((c) => c.id === id);
    }
  }
  function about(e: Entry, c?: Call): { icon: string; text: string } {
    if (e.type !== 'tool') return { icon: 'image', text: 'You sent this' };
    const l = label(e.name, c ? args(c) : {}, e);
    // Where it was says more than which button was pressed there.
    const place = e.name === 'browser' || e.name === 'screen' ? e.view?.title : '';
    return { icon: l.icon, text: place || (e.name === 'read' ? l.what.split(/[\\/]/).pop()! : `${l.verb} ${l.what}`.trim()) };
  }
  /** Newest first. */
  const all = $derived.by(() => {
    const out: Seen[] = [];
    const add = (e: Entry, c?: Call) => {
      if ((e.type !== 'tool' && e.type !== 'user') || !e.images?.length) return;
      const a = about(e, c);
      for (const path of e.images.toReversed()) if (out.length < MOST) out.push({ path, ...a, ts: e.ts });
    };
    for (let i = app.entries.length - 1; i >= 0 && out.length < MOST; i--) {
      const e = app.entries[i];
      add(e, e.type === 'tool' && e.images?.length ? call(i, e.call_id) : undefined);
    }
    // The older part of a long chat isn't loaded, but its pictures are known.
    for (const p of app.early.pictures.toReversed()) add(p.entry, p.call);
    return out;
  });
  const paths = $derived(all.map((p) => p.path));
  const day = (ts: number) => new Date(ts).toDateString();
  const when = (ts: number) => (day(ts) === day(Date.now()) ? '' : new Date(ts).toLocaleDateString([], { day: 'numeric', month: 'short' }) + ', ') + new Date(ts).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
</script>

{#if all.length}
  <div class="gallery">
    <p>{all.length < MOST ? many(all.length, 'picture') : `The last ${MOST} pictures`} Ghost looked at, newest first</p>
    <ul>
      {#each all as p (p.path)}
        <li>
          <Pic path={p.path} tile around={paths} name={p.text} />
          <div title={p.text}><Icon name={p.icon} size={13} /><span class="cut">{p.text}</span><time>{when(p.ts)}</time></div>
        </li>
      {/each}
    </ul>
  </div>
{:else}
  <div class="none"><Icon name="image" size={22} /><b>No pictures yet</b><span>What Ghost sees in its browser, in windows and in image files shows up here.</span></div>
{/if}

<style>
  .gallery { flex: 1; min-height: 0; overflow-y: auto; padding: 12px 14px 18px; container-type: inline-size; }
  p { margin: 0 0 11px; color: var(--faint); }
  ul { list-style: none; margin: 0; padding: 0; display: grid; gap: 14px 12px; grid-template-columns: repeat(auto-fill, minmax(min(100%, 190px), 1fr)); }
  li { min-width: 0; }
  li div { display: flex; align-items: center; gap: 6px; margin-top: 5px; color: var(--faint); font-size: 0.92em; min-width: 0; }
  li div :global(svg) { flex: none; }
  li span { color: var(--soft); flex: 1; min-width: 0; }
  time { flex: none; font-variant-numeric: tabular-nums; }
  .none { flex: 1; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 7px; padding: 28px; text-align: center; color: var(--faint); }
  .none b { color: var(--soft); font-weight: 600; } .none span { max-width: 300px; }
</style>
