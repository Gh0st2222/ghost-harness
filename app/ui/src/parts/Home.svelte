<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { app, base, many, tilde } from '../lib/store.svelte';
  import type { Repo } from '../lib/types';
  import Composer from './Composer.svelte';
  import Connect from './Connect.svelte';
  import Icon from './Icon.svelte';
  import Mark from './Mark.svelte';
  import Menu from './Menu.svelte';

  async function choose() {
    const { open } = await import('@tauri-apps/plugin-dialog');
    const p = await open({ directory: true, title: 'Choose a folder to work in' });
    if (p) set(p);
  }
  function set(p: string) {
    app.project = p;
    app.apart = false;
    app.loadExtras();
  }
  let repo = $state<Repo | null>(null);
  $effect(() => {
    const p = app.project;
    repo = null;
    // Quietly: not being able to look only means that no copy is offered.
    if (p) invoke<Repo | null>('folder_repo', { project: p }).then((r) => p === app.project && (repo = r), () => {});
  });
  const can = $derived(!!repo?.commits);
  $effect(() => {
    if (repo && !can) app.apart = false;
  });
  const left = $derived(repo ? repo.files.length + repo.elsewhere : 0);
  const other = $derived(app.sessions.find((s) => s.running && !s.copy && s.project.toLowerCase() === app.project.toLowerCase()));
  const ideas = [
    ['Explain this project', 'Look through this project and explain how it works: what it does, how the parts fit together, and where I would start changing things.'],
    ['Find and fix a bug', 'Something is broken: '],
    ['Design a page', 'Design and build a page for '],
    ['Work in an app', 'Open an app on my computer and '],
  ];
</script>

<div class="home">
  <div class="in">
    {#if !app.services.some((s) => s.id === 'ghostpro' && s.connected)}
      <div class="promo" aria-label="Ghost Pro">
        <span class="spark" aria-hidden="true"><Icon name="bolt" size={14} /></span>
        <span class="copy"><b>Ghost Pro</b> — DeepSeek V4.1 Flash 1214 included, about $110+ of AI a month, from $20.</span>
        <button class="btn main small" onclick={() => (app.plans = true)}>See plans</button>
      </div>
    {/if}
    <div class="mark"><Mark size={46} glow /></div>
    {#if !app.hasKey}
      <h1>Connect your model</h1>
      <Connect first />
    {:else}
      <h1>{app.project ? `What should we do in ${base(app.project)}?` : 'Choose a folder to begin'}</h1>
      <Composer home />
      <div class="under">
        <Menu cls="btn quiet small" label="Folder to work in" items={[...app.settings.recent_projects.slice(0, 9).map((p) => ({ name: base(p), about: tilde(p), icon: 'folder', on: p === app.project, pick: () => set(p) })), { name: 'Choose another folder', icon: 'plus', pick: choose }]}>
          <Icon name="folder" /><span class="cut p">{app.project ? tilde(app.project) : 'Choose a folder'}</span><Icon name="down" size={12} />
        </Menu>
        {#if can}
          <Menu cls="btn quiet small" label="Where the work happens" items={[
            { name: 'In the project folder', about: 'You see each change in your files right away', icon: 'folder', on: !app.apart, pick: () => (app.apart = false) },
            { name: 'In its own copy', about: 'On a new branch, so several sessions and you can work at the same time. You merge it when it’s good', icon: 'branch', on: app.apart, pick: () => (app.apart = true) },
          ]}><Icon name={app.apart ? 'branch' : 'folder'} />{app.apart ? 'In its own copy' : 'In the project folder'}<Icon name="down" size={12} /></Menu>
        {/if}
      </div>
      {#if can && app.apart}
        <p>Starts from the last commit{repo?.branch ? ` on ${repo.branch}` : ''}.{left ? ` ${many(left, 'uncommitted file')} ${left === 1 ? 'isn’t' : 'aren’t'} part of the copy.` : ''}</p>
      {:else if can && other}
        <p>“{other.title}” is working in this folder too. <button class="link" onclick={() => (app.apart = true)}>Use a separate copy</button></p>
      {/if}
      <ul>{#each ideas as [name, text]}<li><button onclick={() => (app.draft = { text })}>{name}<Icon name="right" size={13} /></button></li>{/each}</ul>
    {/if}
  </div>
</div>

<style>
  .home { flex: 1; display: grid; place-items: center; overflow-y: auto; padding: 24px 26px 60px; }
  .in { width: 100%; max-width: 640px; }
  /* It hovers like something waiting for you, and points at the box where you write. */
  .mark { width: 46px; margin: 0 0 14px 2px; animation: hover 5s ease-in-out infinite; }
  @keyframes hover { 0%, 100% { transform: translate(0, 0) rotate(0deg); } 40% { transform: translate(7px, -5px) rotate(4deg); } 70% { transform: translate(-3px, 3px) rotate(-3deg); } }
  h1 { font-size: 1.85em; line-height: 1.18; font-weight: 600; letter-spacing: -0.018em; margin: 0 0 18px; overflow-wrap: anywhere; text-wrap: balance; }
  .under { display: flex; flex-wrap: wrap; margin: 8px 0 0 -2px; }
  p { margin: 7px 0 0 8px; color: var(--soft); overflow-wrap: anywhere; } .link { text-decoration: underline; text-underline-offset: 3px; } .link:hover { color: var(--text); }
  .p { max-width: 420px; }
  ul { list-style: none; padding: 0; margin: 30px 0 0; border-top: 1px solid var(--line); }
  li button { display: flex; align-items: center; justify-content: space-between; width: 100%; padding: 10px 4px; border-bottom: 1px solid var(--line); color: var(--soft); }
  li button :global(svg) { color: var(--faint); }
  li button:hover { color: var(--text); }
  .promo { display: flex; align-items: center; gap: 10px; margin: 0 0 30px; padding: 6px 6px 6px 9px; border: 1px solid var(--line-strong); border-radius: 12px; background: linear-gradient(90deg, var(--light-wash), transparent 72%), var(--raise); }
  .promo .spark { width: 25px; height: 25px; border-radius: 7px; display: grid; place-items: center; flex: none; background: var(--light); color: var(--side); }
  .promo .copy { flex: 1; min-width: 0; color: var(--soft); font-size: 0.93em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .promo .copy b { color: var(--text); font-weight: 600; }
  .promo .btn { height: 28px; padding: 0 11px; }
</style>
