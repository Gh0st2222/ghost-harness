<script lang="ts">
  import { app, busy } from '../lib/store.svelte';
  import type { Stage } from '../lib/types';
  import Browser from './Browser.svelte';
  import Changes from './Changes.svelte';
  import GitHub from './GitHub.svelte';
  import Jobs from './Jobs.svelte';
  import Icon from './Icon.svelte';
  import Screen from './Screen.svelte';
  import Terminal from './Terminal.svelte';
  const live = $derived(app.now);
  const using = $derived(new Set(Object.values(live.active).map((a) => a.name)));
  let git = $state(false);
  $effect(() => {
    const id = app.meta?.id;
    void app.now.running;
    if (id) app.do<{ repo: unknown }>('repo', { id }).then((r) => app.meta?.id === id && (git = !!r?.repo));
  });
  const changed = $derived(new Set(app.entries.flatMap((e) => (e.type === 'turn' ? e.files.map((f) => f.path) : []))).size);
  const tabs = $derived<{ id: Stage; name: string; lit: boolean; n?: number }[]>([
    { id: 'changes', name: 'Changes', lit: false, n: changed },
    ...(git || app.stage === 'github' ? [{ id: 'github' as Stage, name: 'GitHub', lit: false }] : []),
    { id: 'browser', name: 'Browser', lit: using.has('browser') },
    { id: 'screen', name: 'Window', lit: (!!live.screen.app && live.running) || live.windows.length > 0 },
    { id: 'terminal', name: 'Terminal', lit: false },
    ...(live.processes.length || app.stage === 'jobs' ? [{ id: 'jobs' as Stage, name: 'Background', lit: live.processes.some(busy) }] : []),
  ]);
</script>

<aside class="stage">
  <div class="tabs" role="tablist">
    {#each tabs as t}
      <button role="tab" aria-selected={app.stage === t.id} class:on={app.stage === t.id} onclick={() => app.showStage(t.id)}>{t.name}{#if t.n}<small>{t.n}</small>{/if}{#if t.lit}<i title={t.id === 'jobs' ? 'Running' : 'In use by the agent'}></i>{/if}</button>
    {/each}
    <span class="grow"></span>
    <button class="icon" aria-label="Close the side pane" title="Close (Ctrl+J)" onclick={() => app.showStage(null)}><Icon name="close" size={14} /></button>
  </div>
  {#key app.meta?.id}
    {#if app.stage === 'changes'}<Changes />{:else if app.stage === 'github'}<GitHub />{:else if app.stage === 'browser'}<Browser />{:else if app.stage === 'screen'}<Screen />{:else if app.stage === 'jobs'}<Jobs />{:else}<Terminal />{/if}
  {/key}
</aside>

<style>
  .stage { display: flex; flex-direction: column; min-width: 0; min-height: 0; border-left: 1px solid var(--line); background: var(--bg); }
  :global([data-theme='glass'] .narrow) .stage { background: #1d1f1f; }
  .tabs { display: flex; align-items: center; gap: 2px; padding: 0 8px 0 10px; height: 40px; border-bottom: 1px solid var(--line); flex: none; }
  .tabs [role='tab'] { position: relative; height: 40px; padding: 0 10px; color: var(--faint); display: flex; align-items: center; gap: 7px; }
  .tabs [role='tab']:hover { color: var(--text); }
  .tabs { overflow-x: auto; scrollbar-width: none; } .tabs > * { flex: none; } .tabs > .grow { flex: 1; }
  .tabs .on { color: var(--text); font-weight: 600; }
  .tabs .on::after { content: ''; position: absolute; left: 10px; right: 10px; bottom: -1px; height: 2px; background: var(--text); }
  small { color: var(--faint); font-weight: 400; font-variant-numeric: tabular-nums; }
  i { width: 7px; height: 7px; border-radius: 50%; background: var(--light); box-shadow: 0 0 8px var(--light); }
</style>
