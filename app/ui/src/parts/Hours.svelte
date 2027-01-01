<script lang="ts">
  import { app, span } from '../lib/store.svelte';
  import { doing, type Part } from '../lib/doing';
  import type { Hours } from '../lib/types';
  import Icon from './Icon.svelte';
  let all = $state.raw<Hours[] | null>(null);
  let at = $state(+(localStorage.hours ?? 0));
  let now = $state(Date.now());
  const live = $derived(app.now);
  const spans = ['Last message', '24 hours', 'Whole chat'];
  const rows: { part: Part; name: string; about: string }[] = [
    { part: 'wait', name: 'Waiting', about: 'For a line in a log, or for a command to end' },
    { part: 'think', name: 'Thinking', about: 'The model thinks and writes' },
    { part: 'run', name: 'Commands', about: 'Commands and helpers Ghost stayed with' },
    { part: 'other', name: 'Files, pages, windows', about: 'Reading and changing files, the browser, and everything else' },
    { part: 'condense', name: 'Condensing', about: 'Making room in a long conversation' },
    { part: 'idle', name: 'Standing still', about: 'Nobody worked: it was your turn, a question was open, or Ghost rested' },
  ];
  $effect(() => {
    const id = app.meta!.id;
    const load = async () => {
      const h = await app.do<Hours[]>('hours', { id });
      if (h && app.meta?.id === id) ((all = h), (now = Date.now()));
    };
    load();
    const t = [setInterval(load, 20000), setInterval(() => (now = Date.now()), 1000)];
    return () => t.forEach(clearInterval);
  });
  const h = $derived.by(() => {
    const got = all?.[at];
    if (!got) return null;
    // What goes on right now isn't in the log yet.
    const on: Part = live.running ? doing(live, app.meta!.away).part : 'idle';
    return { ...got, [on]: got[on] + (got.until ? Math.max(0, now - got.until) : 0) };
  });
  const total = $derived(h ? rows.reduce((n, r) => n + h[r.part], 0) : 0);
  const most = $derived(h ? Math.max(1, ...rows.map((r) => h[r.part])) : 1);
  const time = (ms: number) => (ms < 1000 ? '0s' : ms < 600000 ? span(ms) : span(ms).replace(/ \d+s$/, ''));
  const share = (ms: number) => (total ? `${Math.round((ms / total) * 100)}%` : '');
  const pick = (i: number) => ((at = i), (localStorage.hours = i));
</script>

<section class="hours" aria-label="Where the time went">
  <header>
    <b>Where the time went</b>
    <div role="group" aria-label="Stretch of time">{#each spans as s, i}<button class:on={at === i} aria-pressed={at === i} title={['Since your last message', 'The last 24 hours', 'From the beginning'][i]} onclick={() => pick(i)}>{s}</button>{/each}</div>
    <button class="icon" aria-label="Close" title="Close" onclick={() => (app.hours = false)}><Icon name="close" size={14} /></button>
  </header>
  {#if h}
    <dl>
      {#each rows as r (r.part)}{#if h[r.part] >= 1000 || r.part !== 'condense'}
        <dt title={r.about}>{r.name}</dt>
        <dd title={r.about}><span class="track"><i class:quiet={r.part === 'idle'} style:width="{(h[r.part] / most) * 100}%"></i></span><span class="v">{time(h[r.part])}</span><small>{share(h[r.part])}</small></dd>
      {/if}{/each}
    </dl>
    {#if h.top.length}
      <h3>What took longest</h3>
      <ol>{#each h.top as [name, ms, n]}<li><span class="cut" title={name}>{name}</span><small>{n > 1 ? `${n} times` : ''}</small><span class="v">{time(ms)}</span></li>{/each}</ol>
    {/if}
  {:else}<p>Adding it up</p>{/if}
</section>

<style>
  .hours { margin-bottom: 10px; padding: 11px 16px 14px; border: 1px solid var(--line-strong); border-radius: 12px; background: var(--float); box-shadow: var(--shadow); max-height: 56vh; overflow-y: auto; }
  header { display: flex; align-items: center; flex-wrap: wrap; gap: 6px 14px; margin-bottom: 9px; }
  header b { font-weight: 600; } header div { display: flex; flex-wrap: wrap; gap: 2px; flex: 1; justify-content: flex-end; }
  header div button { color: var(--faint); padding: 4px 9px; border-radius: 6px; } header div button:hover { color: var(--text); } header .on { color: var(--text); background: var(--press); }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 6px 16px; margin: 0; align-items: center; }
  dt { color: var(--soft); } dd { margin: 0; display: flex; align-items: center; gap: 12px; }
  .track { flex: 1; height: 8px; } i { display: block; height: 8px; min-width: 2px; border-radius: 0 4px 4px 0; background: var(--light); } i.quiet { background: var(--faint); }
  .v { width: 62px; text-align: right; font-variant-numeric: tabular-nums; flex: none; } dd small { width: 34px; text-align: right; }
  small { color: var(--faint); font-variant-numeric: tabular-nums; flex: none; }
  h3 { margin: 14px 0 5px; font: inherit; color: var(--faint); }
  ol { list-style: none; margin: 0; padding: 0; display: grid; gap: 4px; } li { display: flex; gap: 12px; align-items: baseline; } li .cut { flex: 1; min-width: 0; color: var(--soft); }
  p { margin: 0; color: var(--faint); }
</style>
