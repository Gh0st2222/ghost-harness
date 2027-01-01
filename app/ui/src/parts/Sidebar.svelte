<script lang="ts">
  import { app, base, home, many } from '../lib/store.svelte';
  import type { CopyState, Meta } from '../lib/types';
  import Icon from './Icon.svelte';
  import Mark from './Mark.svelte';
  import Menu from './Menu.svelte';
  let { narrow }: { narrow: boolean } = $props();
  let find = $state('');
  let renaming = $state('');
  let removing = $state('');
  let copy = $state<CopyState | null>(null);
  async function remove(s: Meta) {
    copy = s.copy ? ((await app.copyState(s.id)) ?? null) : null;
    removing = s.id;
  }

  let old = $state(false);
  /** Sessions whose text contains what is looked for, with the place. */
  let inside = $state.raw<[string, string][]>([]);
  $effect(() => {
    const words = find.trim();
    inside = [];
    if (words.length < 3) return;
    const t = setTimeout(() => app.do<[string, string][]>('search_sessions', { words }).then((r) => r && words === find.trim() && (inside = r)), 250);
    return () => clearTimeout(t);
  });
  const archived = $derived(app.sessions.filter((s) => s.archived).length);

  const day = 86400000;
  const groups = $derived.by(() => {
    const q = find.trim().toLowerCase();
    const list = app.sessions.filter((s) => (q || !s.archived || old) && (!q || (s.title + ' ' + base(home(s)) + ' ' + (s.copy?.branch ?? '')).toLowerCase().includes(q)));
    const today = new Date().setHours(0, 0, 0, 0);
    const name = (s: Meta) => (s.archived ? 'Archived' : s.pinned ? 'Pinned' : s.updated >= today ? 'Today' : s.updated >= today - day ? 'Yesterday' : s.updated >= today - 6 * day ? 'This week' : 'Older');
    const out: [string, Meta[]][] = [];
    for (const g of ['Pinned', 'Today', 'Yesterday', 'This week', 'Older', 'Archived']) {
      const l = list.filter((s) => name(s) === g);
      if (l.length) out.push([g, l]);
    }
    return out;
  });
  const shown = $derived(new Set(groups.flatMap(([, l]) => l.map((s) => s.id))));
  const hits = $derived(inside.filter(([id]) => !shown.has(id)).map(([id, text]) => ({ s: app.sessions.find((s) => s.id === id), text })).filter((h) => h.s));
  function rename(s: Meta, e: Event) {
    const t = (e.target as HTMLInputElement).value.trim();
    if (renaming === s.id && t && t !== s.title) app.change({ title: t }, s.id);
    renaming = '';
  }
  const grab = (n: HTMLInputElement) => (n.focus(), n.select());
</script>

<nav class:narrow>
  <div class="top" data-tauri-drag-region>
    <Mark size={19} /><b data-tauri-drag-region>Ghost</b><span class="grow" data-tauri-drag-region></span>
    <button class="icon" aria-label="Hide sessions" title="Hide sessions (Ctrl+B)" onclick={() => { app.sidebar = false; localStorage.sidebar = 'off'; }}><Icon name="side" /></button>
  </div>
  <div class="acts">
    <button class="row" class:on={!app.meta} onclick={() => app.home_()}><Icon name="plus" /><span class="grow">New session</span><kbd>Ctrl N</kbd></button>
    {#if app.sessions.length > 5}
      <label class="row"><Icon name="search" /><input class="grow" placeholder="Find a session" bind:value={find} spellcheck="false" /></label>
    {/if}
  </div>
  <div class="list">
    {#each groups as [name, list] (name)}
      <h2>{name}</h2>
      {#each list as s (s.id)}
        {#if renaming === s.id}
          <input class="field name" value={s.title} use:grab onblur={(e) => rename(s, e)} onkeydown={(e) => { if (e.key === 'Enter') rename(s, e); if (e.key === 'Escape') { renaming = ''; e.stopPropagation(); } }} />
        {:else if removing === s.id && copy?.exists}
          <div class="sure"><span>Delete this session and its copy?
            {#if copy.uncommitted}<b>{many(copy.uncommitted, 'uncommitted file')} would be lost.</b>{/if}
            {#if copy.ahead}{many(copy.ahead, 'commit')} not in {copy.target ?? 'the project'} yet {copy.ahead === 1 ? 'stays' : 'stay'} on the branch {s.copy!.branch}.{/if}</span>
            <div><button class="btn small danger" onclick={() => ((removing = ''), app.remove(s.id, true))}>Delete both</button><button class="btn small quiet" onclick={() => ((removing = ''), app.remove(s.id))}>Only the session</button><button class="btn small quiet" onclick={() => (removing = '')}>Keep</button></div></div>
        {:else if removing === s.id}
          <div class="sure"><span>Delete this session? Its files stay.</span><div><button class="btn small danger" onclick={() => ((removing = ''), app.remove(s.id, !!s.copy))}>Delete</button><button class="btn small quiet" onclick={() => (removing = '')}>Keep</button></div></div>
        {:else}
          <div class="row s" class:on={app.meta?.id === s.id}>
            <button class="open" onclick={() => { app.open(s.id); if (narrow) app.sidebar = false; }}>
              <span class="cut">{s.title}</span>
              <small class="cut">{base(home(s))}{#if s.copy}<i title="Works in its own copy, on the branch {s.copy.branch}"><Icon name="branch" size={11} /></i>{/if}</small>
            </button>
            {#if s.waiting}<span class="wait" title="Needs you"></span>{:else if s.running}<span class="run" title="Working"></span>{/if}
            <span class="more"><Menu end cls="icon" label="Session options" items={[
              { name: s.pinned ? 'Unpin' : 'Pin', icon: 'pin', pick: () => app.change({ pinned: !s.pinned }, s.id) },
              { name: 'Rename', icon: 'pencil', pick: () => (renaming = s.id) },
              { name: 'Save as Markdown', icon: 'file', pick: () => app.export(s) },
              { name: s.archived ? 'Bring back' : 'Archive', icon: 'archive', pick: () => app.archive(s) },
              { name: 'Open folder', icon: 'folder', pick: () => app.do('open_path', { path: s.project }) },
              { name: 'Delete', icon: 'trash', danger: true, pick: () => remove(s) },
            ]}><Icon name="dots" /></Menu></span>
          </div>
        {/if}
      {/each}
    {:else}
      {#if !hits.length}<p>{find ? 'No session matches.' : archived ? 'All sessions are archived.' : 'Your sessions will be listed here.'}</p>{/if}
    {/each}
    {#if hits.length}
      <h2>In the conversation</h2>
      {#each hits as h (h.s!.id)}<button class="row hit" class:on={app.meta?.id === h.s!.id} onclick={() => { app.open(h.s!.id); if (narrow) app.sidebar = false; }}><span class="cut">{h.s!.title}</span><small>{h.text}</small></button>{/each}
    {/if}
    {#if archived && !find}<button class="row arch" aria-expanded={old} onclick={() => (old = !old)}><Icon name="archive" size={14} />{old ? 'Hide archived' : `Archived (${archived})`}</button>{/if}
  </div>
  {#each app.uploads.filter((u) => u.error && u.who !== 'later' && !(u.next && app.sessions.some((s) => s.running && home(s) === u.project))) as u (u.project)}<button class="row foot new failed" title={u.error} onclick={() => app.showUpload(u.project)}><i></i><span class="grow cut">{u.next ? `A problem in ${base(u.project)}` : `${base(u.project)} isn’t being pushed`}</span></button>{/each}
  {#if app.spare.error && app.settings.copy_to}<button class="row foot new failed" title={app.spare.error} onclick={() => ((app.section = 'copy'), (app.dialog = 'settings'))}><i></i><span class="grow">The second copy didn’t work</span></button>{/if}
  {#if !app.hasPro}
    <button class="promo" aria-label="Ghost Pro" onclick={() => (app.plans = true)}>
      <span class="spark" aria-hidden="true"><Icon name="bolt" size={13} /></span>
      <span class="grow"><b>Ghost Pro</b><small>DeepSeek V4.1 Flash 1214 included, about $110+ of AI a month, from $20</small></span>
      <span class="go">See plans</span>
    </button>
  {/if}
  {#if app.acct}
    {@const u = app.acct.user}
    {@const face = app.pic(u.picture)}
    <div class="me" title={[u.name, u.username && `@${u.username}`, u.email].filter(Boolean).join(' · ')}>
      <span class="face" aria-hidden="true">{#if face}<img src={face} alt="" />{:else}{(u.username || u.name || u.email || '?').trim().charAt(0).toUpperCase()}{/if}</span>
      <span class="who"><b class="cut">{u.username || u.name || u.email}</b>{#if u.email}<small class="cut">{u.email}</small>{/if}</span>
      <button class="icon out" aria-label="Sign out" title="Sign out" onclick={() => app.signOutAccount()}><Icon name="exit" size={15} /></button>
    </div>
  {:else}
    <button class="row foot" onclick={() => (app.plans = true)} title="Sign in to Ghost Pro"><Icon name="person" /><span class="grow">Sign in</span></button>
  {/if}
  <button class="row foot" onclick={() => (app.dialog = 'settings')}><Icon name="gear" /><span class="grow">Settings</span><kbd>Ctrl ,</kbd></button>
</nav>

<style>
  nav { width: 256px; flex: none; display: flex; flex-direction: column; background: var(--side); border-right: 1px solid var(--line); }
  nav.narrow { position: fixed; inset: 0 auto 0 0; z-index: 20; box-shadow: var(--shadow); }
  :global([data-theme='glass']) nav.narrow { background: #1b1d1d; }
  .top { display: flex; align-items: center; gap: 9px; height: 42px; padding: 0 8px 0 15px; flex: none; }
  b { font-weight: 700; font-size: 1.07em; letter-spacing: -0.01em; }
  .acts { padding: 6px 8px 8px; }
  .acts :global(svg) { color: var(--soft); flex: none; }
  label input { background: none; border: 0; padding: 0; user-select: text; }
  .list { flex: 1; overflow-y: auto; padding: 0 8px 12px; }
  h2 { margin: 12px 0 4px; padding: 0 9px; font: 400 0.8em var(--mono); color: var(--faint); }
  .s { padding: 0 2px 0 0; min-height: 44px; position: relative; }
  .open { flex: 1; min-width: 0; padding: 5px 0 5px 9px; line-height: 1.32; }
  .open span, .open small { display: block; }
  small { color: var(--faint); font-size: 0.88em; }
  .hit { display: block; padding: 6px 9px; } .hit span { display: block; } .hit small { display: -webkit-box; -webkit-line-clamp: 2; line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; line-height: 1.35; overflow-wrap: anywhere; }
  .arch { color: var(--faint); margin-top: 10px; }
  .more { width: 0; overflow: hidden; }
  .s:hover .more, .s:focus-within .more { width: 30px; overflow: visible; }
  .run, .wait { width: 8px; height: 8px; border-radius: 50%; background: var(--light); flex: none; margin-right: 6px; }
  .run { animation: breathe 2.4s steps(4) infinite; }
  .wait { background: none; border: 2px solid var(--warn); width: 9px; height: 9px; }
  @keyframes breathe { 50% { opacity: 0.3; } }
  .name { margin: 4px 0; }
  .sure { padding: 8px 9px; border: 1px solid var(--line-strong); border-radius: 7px; margin: 3px 0; }
  .sure { overflow-wrap: anywhere; } .sure b { font: inherit; color: var(--warn); }
  small i { color: var(--faint); margin-left: 6px; } small i :global(svg) { vertical-align: -1px; }
  .sure div { display: flex; flex-wrap: wrap; gap: 6px; margin-top: 7px; }
  p { color: var(--faint); padding: 8px 9px; margin: 0; }
  .foot { width: auto; margin: 6px 8px 8px; flex: none; }
  .new { margin-bottom: 0; } .new i { width: 8px; height: 8px; margin: 0 4px; border-radius: 50%; background: var(--light); flex: none; } .new + .foot { margin-top: 2px; } .failed i { background: var(--warn); }
  .foot :global(svg) { color: var(--soft); }
  .promo { display: grid; grid-template-columns: auto 1fr; gap: 2px 9px; flex: none; margin: 6px 8px 0; padding: 9px 10px; border: 1px solid var(--line-strong); border-radius: 10px; background: linear-gradient(160deg, var(--light-wash), transparent 70%), var(--raise); }
  .promo:hover { border-color: var(--faint); }
  .spark { width: 22px; height: 22px; border-radius: 6px; display: grid; place-items: center; background: var(--light); color: #0d1f19; } .promo b { display: block; line-height: 22px; font-size: 1em; }
  .promo small { line-height: 1.38; } .promo .go { grid-column: 2; font-weight: 550; font-size: 0.93em; } .promo:hover .go { text-decoration: underline; text-underline-offset: 3px; }
  /* Who is signed in: their picture, username and e-mail, with Sign out. Sits above Settings, like the way out. */
  .me { display: flex; align-items: center; gap: 9px; flex: none; margin: 6px 8px 2px; padding: 5px 5px 5px 7px; border: 1px solid var(--line); border-radius: 9px; background: var(--raise); }
  .me:hover { border-color: var(--line-strong); }
  .face { width: 26px; height: 26px; flex: none; border-radius: 50%; display: grid; place-items: center; overflow: hidden; background: var(--light-wash); color: var(--light); font-weight: 650; font-size: 0.82em; }
  .face img { width: 100%; height: 100%; object-fit: cover; display: block; }
  .who { flex: 1; min-width: 0; line-height: 1.25; } .who b, .who small { display: block; } .who b { font-weight: 600; } .who small { color: var(--faint); font-weight: 400; font-size: 0.84em; }
  .me .out { width: 24px; height: 24px; }
</style>
