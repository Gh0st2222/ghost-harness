<script lang="ts">
  import { app, base, home } from '../lib/store.svelte';
  import Icon from './Icon.svelte';
  let { toggleSide }: { toggleSide: () => void } = $props();
  let q = $state('');
  let at = $state(0);
  const theme = (t: string) => () => ((app.settings.theme = t), app.save());
  const acts = $derived([
    { icon: 'plus', name: 'New session', about: 'Ctrl N', run: () => app.home_() },
    { icon: 'gear', name: 'Settings', about: 'Ctrl ,', run: () => setTimeout(() => (app.dialog = 'settings')) },
    { icon: 'side', name: 'Show or hide sessions', about: 'Ctrl B', run: toggleSide },
    ...(app.meta ? [
      { icon: 'diff', name: 'Show changes', about: '', run: () => app.showStage('changes') },
      { icon: 'branch', name: 'Show GitHub', about: '', run: () => app.showStage('github') },
      { icon: 'globe', name: 'Show the browser', about: '', run: () => app.showStage('browser') },
      { icon: 'cursor', name: 'Show the window it uses', about: '', run: () => app.showStage('screen') },
      { icon: 'image', name: 'Show the gallery', about: '', run: () => app.showStage('gallery') },
      { icon: 'terminal', name: 'Open a terminal here', about: '', run: () => app.showStage('terminal') },
      ...(app.now.processes.length ? [{ icon: 'terminal', name: 'Show background commands', about: '', run: () => app.showStage('jobs') }] : []),
      { icon: 'file', name: 'Save this conversation as Markdown', about: '', run: () => app.export(app.meta!) },
      { icon: 'archive', name: app.meta.archived ? 'Bring this session back' : 'Archive this session', about: '', run: () => app.archive(app.meta!) },
      { icon: 'folder', name: 'Open the project folder', about: '', run: () => app.do('open_path', { path: app.meta!.project }) },
    ] : []),
    { icon: 'window', name: 'Theme: Blood', about: 'black and red', run: theme('blood') },
    { icon: 'window', name: 'Theme: Graphite', about: 'dark', run: theme('graphite') },
    { icon: 'window', name: 'Theme: Paper', about: 'light', run: theme('paper') },
    { icon: 'window', name: 'Theme: Glass', about: 'see-through', run: theme('glass') },
    ...app.sessions.map((s) => ({ icon: 'right', name: s.title, about: base(home(s)), run: () => app.open(s.id) })),
  ]);
  const hits = $derived(acts.filter((a) => q.toLowerCase().split(/\s+/).every((w) => (a.name + ' ' + a.about).toLowerCase().includes(w))).slice(0, 60));
  $effect(() => { q; at = 0; });
  function run(i: number) {
    app.dialog = null;
    hits[i]?.run();
  }
  function keys(e: KeyboardEvent) {
    if (e.key === 'ArrowDown') at = (at + 1) % Math.max(1, hits.length);
    else if (e.key === 'ArrowUp') at = (at + hits.length - 1) % Math.max(1, hits.length);
    else if (e.key === 'Enter') run(at);
    else return;
    e.preventDefault();
    setTimeout(() => document.querySelector('.palette .on')?.scrollIntoView({ block: 'nearest' }));
  }
  const grab = (n: HTMLElement) => n.focus();
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onclick={(e) => e.target === e.currentTarget && (app.dialog = null)}>
  <div class="float palette" role="dialog" aria-label="Go to">
    <input use:grab bind:value={q} onkeydown={keys} placeholder="Go to a session or do something" spellcheck="false" />
    <div class="list">
      {#each hits as h, i}<button class="row" class:on={i === at} onclick={() => run(i)}><Icon name={h.icon} /><span class="grow cut">{h.name}</span><span class="about">{h.about}</span></button>{:else}<p>Nothing matches.</p>{/each}
    </div>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 60; background: rgb(0 0 0 / 0.38); display: flex; justify-content: center; align-items: flex-start; padding: 13vh 20px 20px; }
  .palette { position: static; width: min(580px, 100%); padding: 0; overflow: hidden; }
  input { width: 100%; height: 50px; padding: 0 17px; background: none; border: 0; border-bottom: 1px solid var(--line); font-size: 1.1em; user-select: text; }
  .list { max-height: 370px; overflow-y: auto; padding: 6px; }
  .row :global(svg), .about { color: var(--faint); flex: none; }
  p { margin: 0; padding: 12px; color: var(--faint); }
</style>
