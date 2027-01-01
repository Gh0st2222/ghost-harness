<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { app, count, kept, many } from '../lib/store.svelte';
  import type { Changes, Note } from '../lib/types';
  import { gaps } from '../lib/undo';
  import Commit from './Commit.svelte';
  import Diff from './Diff.svelte';
  import Icon from './Icon.svelte';
  let data = $state.raw<Changes | null>(null);
  let open = $state<Record<string, boolean>>({});
  let sure = $state('');
  /** The comment being written. Kept here, so it survives when the agent changes the file meanwhile. */
  let draft = $state<Note | null>(null);
  const notes = $derived(app.notes[app.meta!.id] ?? []);
  const stray = $derived(data ? notes.filter((n) => !data!.files.some((f) => f.path === n.file)) : []);
  const set = (l: Note[]) => app.setNotes(app.meta!.id, l);
  const review = (file: string) => ({
    notes: notes.filter((n) => n.file === file),
    draft: draft?.file === file ? draft : null,
    write: (n: Omit<Note, 'file'>) => (draft = { ...n, file }),
    save: () => {
      if (draft?.text.trim()) set([...notes.filter((n) => n.id !== draft!.id), { ...draft, text: draft.text.trim() }]);
      draft = null;
    },
    cancel: () => (draft = null),
    remove: (id: string) => set(notes.filter((n) => n.id !== id)),
  });
  /** Pictures say more than "Binary file". SVG also has text to compare. */
  const pictured = (f: { path: string; kind: string }) => f.kind !== 'deleted' && /\.(png|jpe?g|gif|webp|bmp|svg)$/i.test(f.path);
  const see = (path: string) => invoke<{ url: string; path: string }>('show_picture', { id: app.meta!.id, path });
  let sending = $state(false);
  async function sendNotes() {
    if (!app.hasKey) return ((app.section = 'account'), void (app.dialog = 'settings'));
    const at = (n: Note) => (n.line ? `, ${n.old ? 'removed line' : 'line'} ${n.line}` : '');
    const text = notes.map((n, i) => `${i + 1}. ${n.file}${at(n)}\n${n.code.trim() ? `   > ${n.code.trim()}\n` : ''}   ${n.text.replace(/\n/g, '\n   ')}`).join('\n\n');
    sending = true;
    const sent = notes.map((n) => n.id);
    if (await app.send(`My comments on your changes:\n\n${text}`, [])) set(notes.filter((n) => !sent.includes(n.id)));
    sending = false;
  }
  const live = $derived(app.now);
  const turns = $derived(app.entries.filter((e) => e.type === 'turn' && e.files.length));
  const last = $derived(turns.at(-1)?.id ?? app.early.turn);

  async function load() {
    data = await app.changes({ turn: app.stageTurn });
  }
  let timer = 0;
  $effect(() => {
    void [app.entries.length, app.stageTurn];
    clearTimeout(timer);
    timer = window.setTimeout(load, data ? 700 : 0);
    return () => clearTimeout(timer);
  });
  const patches = $derived.by(() => {
    const m = new Map<string, string>();
    for (const p of (data?.patch ?? '').split(/^(?=diff --git )/m)) {
      const name = p.match(/^\+\+\+ b\/(.*)$/m)?.[1] ?? p.match(/^--- a\/(.*)$/m)?.[1] ?? p.match(/^diff --git a\/(.*?) b\//)?.[1];
      if (name) m.set(name.trim(), p);
    }
    return m;
  });
  /** The states of a file before and after, by which a look at it is remembered. */
  const states = $derived(new Map([...patches].map(([f, p]) => {
    const m = p.match(/^index (\w+)\.\.(\w+)/m);
    return [f, m ? [m[1], m[2]] : ['', String(p.length)]] as [string, [string, string]];
  })));
  const seen = (f: string) => app.hasSeen(f, ...(states.get(f) ?? ['', '-']));
  /** It was looked at, and has changed since. */
  const stale = (f: string) => !seen(f) && !!app.viewed[app.meta!.id]?.[f]?.length;
  const done = $derived((data?.files ?? []).filter((f) => seen(f.path)).length);
  function look(f: string) {
    const on = !seen(f);
    app.setSeen(f, ...(states.get(f) ?? ['', '-']), on);
    open[f] = !on;
  }
  const clean = $derived(data?.files.filter((f) => !f.mixed).map((f) => f.path) ?? []);
  let find = $state('');
  let shut = $state<Record<string, boolean>>({});
  let wrap = $state(localStorage.wrapDiff !== 'off');
  const read = (blob: string) => invoke<string>('recorded', { id: app.meta!.id, blob });
  async function openFile(path: string) {
    const how = await app.do<string>('open_file', { id: app.meta!.id, path });
    if (how === 'text') app.say('Opened as text.');
    else if (how === 'show') app.say('Shown in Explorer. Opening this kind of file could run a program.');
  }
  let told = $state(false);
  const total = $derived((data?.files ?? []).reduce((n, f) => ({ a: n.a + f.added, d: n.d + f.removed }), { a: 0, d: 0 }));
  const cutName = (p: string): [string, string] => { const i = p.lastIndexOf('/') + 1; return [p.slice(0, i), p.slice(i)]; };
  /** Many files are easier to survey by folder. A few stand on their own. */
  const groups = $derived.by(() => {
    const q = find.trim().toLowerCase();
    const files = (data?.files ?? []).filter((f) => f.path.toLowerCase().includes(q));
    if ((data?.files.length ?? 0) <= 8) return files.length ? [{ dir: null as string | null, files }] : [];
    const m = new Map<string, typeof files>();
    for (const f of files) { const d = cutName(f.path)[0]; m.set(d, [...(m.get(d) ?? []), f]); }
    return [...m].sort(([a], [b]) => a.localeCompare(b)).map(([dir, files]) => ({ dir: dir as string | null, files }));
  });
  const anyOpen = $derived((data?.files ?? []).some((f) => isOpen(f.path)));
  const setAll = (on: boolean) => { for (const f of data?.files ?? []) open[f.path] = on; if (on) shut = {}; };
  const isOpen = (p: string) => open[p] ?? (data!.files.length <= 6 && !seen(p));
  async function undo(paths: string[]) {
    sure = '';
    const r = await app.do<{ done: string[]; kept: string[] }>('restore', { id: app.meta!.id, from: data!.from, now: data!.now, paths });
    if (r) app.say(`Restored ${count(r.done)}.${kept(r.kept)}`);
    load();
  }
</script>

<div class="top">
  <div class="seg">
    <button class:on={!app.stageTurn} onclick={() => (app.stageTurn = null)}>Whole session</button>
    <button class:on={!!app.stageTurn} disabled={!last} onclick={() => (app.stageTurn = last)}>{app.stageTurn && app.stageTurn !== last ? 'Earlier turn' : 'Last turn'}</button>
  </div>
  <span class="grow"></span>
  {#if clean.length && data && !live.running}
    {#if sure === '*'}<button class="btn small danger" onclick={() => undo(clean)}>Undo {clean.length}{clean.length < data.files.length ? `, keep ${data.files.length - clean.length} with other work` : ''}</button><button class="btn small quiet" onclick={() => (sure = '')}>Keep</button>
    {:else}<button class="btn small quiet" onclick={() => (sure = '*')}><Icon name="undo" size={14} />Undo all</button>{/if}
  {/if}
</div>
{#if data?.files.length}
  <div class="sum">
    <span>{done ? `${done} of ${data.files.length} viewed` : many(data.files.length, 'file')}</span><span class="mono">{#if total.a}<i class="a">+{total.a}</i>{/if} {#if total.d}<i class="d">−{total.d}</i>{/if}</span>
    {#if data.files.length > 8}<input class="field grow" bind:value={find} placeholder="Find a file" aria-label="Find a file" spellcheck="false" onkeydown={(e) => { if (e.key === 'Escape' && find) ((find = ''), e.stopPropagation()); }} />{:else}<span class="grow"></span>{/if}
    <button class="btn small quiet" onclick={() => setAll(!anyOpen)}>{anyOpen ? 'Close all' : 'Open all'}</button>
    <button class="icon" class:on={wrap} title="Wrap long lines" aria-label="Wrap long lines" aria-pressed={wrap} onclick={() => ((wrap = !wrap), (localStorage.wrapDiff = wrap ? 'on' : 'off'))}><Icon name="wrap" size={14} /></button>
  </div>
{/if}
<div class="files">
  {#if stray.length}
    <section class="stray"><b>Comments on files that aren’t shown here</b>
      {#each stray as n (n.id)}<div><span class="grow"><span class="mono">{n.file}</span> {n.text}</span><button class="icon" aria-label="Discard this comment" onclick={() => review(n.file).remove(n.id)}><Icon name="close" size={13} /></button></div>{/each}
    </section>
  {/if}
  {#if data}
    {@const missing = gaps(data)}
    {#if missing.length}<button class="gap" class:cut={!told && data.files.length > 0} aria-expanded={told} title={told ? undefined : 'Show all of it'} onclick={() => (told = !told)}><Icon name="warn" size={13} /> {missing.join(' ')}</button>{/if}
    {#if !data.files.length && !missing.length}<div class="nothing"><p><b>No changes yet</b>Files that Ghost adds or edits {app.stageTurn ? 'in this turn' : 'in this session'} appear here. You can comment on single lines, take changes back and commit them.</p></div>{/if}
    {#if data.files.length && !groups.length}<p class="empty">No file has that in its name.</p>{/if}
  {/if}
  {#each groups as g (g.dir)}
  {#if g.dir !== null}<button class="dir" aria-expanded={!shut[g.dir]} onclick={() => (shut[g.dir!] = !shut[g.dir!])}><span class="c" class:open={!shut[g.dir]}><Icon name="right" size={13} /></span><span class="mono cut">{g.dir || 'Project folder'}</span><small>{g.files.length}</small></button>{/if}
  {#each g.dir !== null && shut[g.dir] && !find ? [] : g.files as f (f.path)}
    {@const [dir, name] = cutName(f.path)}
    <section class:in={g.dir !== null} class:seen={seen(f.path)}>
      <div class="head">
        <button class="grow name" title={f.path} onclick={() => (open[f.path] = !isOpen(f.path))} aria-expanded={isOpen(f.path)}>
          <span class="c" class:open={isOpen(f.path)}><Icon name="right" size={13} /></span>
          <span class="mono path">{#if g.dir === null && dir}<span class="cut">{dir}</span>{/if}<b class="cut">{name}</b></span>
          {#if f.kind !== 'modified'}<small>{f.kind === 'added' ? 'new' : f.kind}</small>{/if}
          {#if stale(f.path)}<small class="has">changed since you viewed it</small>{/if}
          {#if notes.some((n) => n.file === f.path)}<small class="has">{many(notes.filter((n) => n.file === f.path).length, 'comment')}</small>{/if}
          {#if f.added || f.removed}<span class="mono n">{#if f.added}<i class="a">+{f.added}</i>{/if} {#if f.removed}<i class="d">−{f.removed}</i>{/if}</span>{/if}
        </button>
        <div class="acts" class:stay={sure === f.path}>
        <button class="icon" title="Comment on this file" aria-label="Comment on this file" onclick={() => ((open[f.path] = true), review(f.path).write({ id: crypto.randomUUID(), line: 0, old: false, code: '', text: '' }))}><Icon name="comment" size={14} /></button>
        {#if sure === f.path}<button class="btn small danger" onclick={() => undo([f.path])}>{f.mixed ? 'Undo everything in it' : 'Undo'}</button><button class="btn small quiet" onclick={() => (sure = '')}>Keep</button>
        {:else if !live.running}<button class="icon" title="Undo the changes to this file" aria-label="Undo the changes to this file" onclick={() => (sure = f.path)}><Icon name="undo" size={14} /></button>{/if}
        {#if f.kind !== 'deleted'}<button class="icon" title="Open the file" aria-label="Open the file" onclick={() => openFile(f.path)}><Icon name="open" size={14} /></button>{/if}
        <button class="icon" title="Show in Explorer" aria-label="Show in Explorer" onclick={() => app.do('open_path', { path: app.meta!.project + '\\' + f.path.replace(/\//g, '\\') })}><Icon name="folder" size={14} /></button>
        </div>
        <button class="view" role="checkbox" aria-checked={seen(f.path)} title={seen(f.path) ? 'Viewed' : 'Mark as viewed'} aria-label="{f.path}, viewed" onclick={() => look(f.path)}><i><Icon name="check" size={11} /></i></button>
      </div>
      {#if f.mixed}<p class="mix">{f.mixed}. Undo takes that back as well.</p>{/if}
      {#if isOpen(f.path)}
        {@const p = patches.get(f.path)}
        {#if pictured(f)}{#key p}{#await see(f.path) then s}<button class="pic" aria-label="Enlarge picture" onclick={() => (app.zoom = { src: s.url, path: s.path })}><img src={s.url} alt={f.path} /></button>{:catch}<p class="none">The picture can’t be shown</p>{/await}{/key}{/if}
        {#if p?.includes('@@') || review(f.path).notes.length || draft?.file === f.path}<Diff patch={p ?? ''} review={review(f.path)} {wrap} {read} />{/if}
        {#if !p?.includes('@@') && !pictured(f)}<p class="none">{p?.includes('Binary') ? 'Binary file' : 'No text to show'}</p>{/if}
      {/if}
    </section>
  {/each}
  {/each}
</div>
{#if notes.length}
  <div class="bar"><span class="grow">{many(notes.length, 'comment')}</span>
    <button class="btn small quiet" onclick={() => set([])}>Discard</button>
    <button class="btn small main" disabled={sending} onclick={sendNotes}>Send to Ghost</button></div>
{/if}
<Commit {data} />

<style>
  .bar { display: flex; align-items: center; gap: 6px; padding: 8px 12px 8px 14px; border-top: 1px solid var(--line-strong); flex: none; }
  .stray { padding: 10px 8px 10px 14px; color: var(--soft); } .stray b { font-weight: 550; color: var(--text); } .stray div { display: flex; align-items: center; overflow-wrap: anywhere; }
  .has { color: var(--soft); }
  .top { display: flex; align-items: center; gap: 6px; padding: 8px 10px 8px 12px; flex: none; min-height: 45px; }
  .sum { display: flex; align-items: center; gap: 9px; padding: 0 8px 7px 14px; flex: none; color: var(--soft); white-space: nowrap; } .sum .field { height: 28px; min-width: 60px; } .sum .btn { margin-right: -8px; }
  .gap { display: block; width: 100%; padding: 8px 14px; border-top: 1px solid var(--line); color: var(--faint); font-size: 0.93em; } .gap:hover { color: var(--soft); } .gap :global(svg) { vertical-align: -2px; margin-right: 5px; }
  .dir { display: flex; align-items: center; gap: 8px; width: 100%; min-height: 32px; padding: 0 14px 0 8px; border-top: 1px solid var(--line); color: var(--soft); } .dir:hover { background: var(--hover); }
  .in .name { padding-left: 15px; }
  .path { display: flex; min-width: 0; } .path > .cut { flex: 0 100 auto; color: var(--faint); } .path > b.cut { flex: 0 1 auto; font-weight: 400; color: var(--text); }
  .acts { position: absolute; right: 38px; display: flex; align-items: center; background: var(--float); border-radius: 7px; opacity: 0; pointer-events: none; } .acts.stay { position: static; background: none; }
  .view { display: grid; place-items: center; width: 28px; height: 30px; flex: none; } .view i { display: grid; place-items: center; width: 15px; height: 15px; border: 1.3px solid var(--faint); border-radius: 4px; color: transparent; transition: background 0.12s, border-color 0.12s; }
  .view:hover i { border-color: var(--text); } .view[aria-checked='true'] i { background: var(--soft); border-color: var(--soft); color: var(--bg); }
  section.seen .path, section.seen .n { opacity: 0.55; } section.seen .path > b.cut { color: var(--soft); }
  .head:hover .acts, .head:focus-within .acts, .acts.stay { opacity: 1; pointer-events: auto; }
  .nothing { height: 100%; display: grid; place-items: center; padding: 24px; } .nothing p { max-width: 340px; color: var(--faint); margin: 0; text-wrap: pretty; } .nothing b { display: block; color: var(--text); font-weight: 600; margin-bottom: 4px; }
  .seg { display: flex; border: 1px solid var(--line-strong); border-radius: 7px; overflow: hidden; }
  .seg button { height: 27px; padding: 0 11px; color: var(--soft); font-size: 0.93em; }
  .seg .on { background: var(--press); color: var(--text); }
  .files { flex: 1; overflow-y: auto; }
  .mix { margin: 0; padding: 0 14px 8px 36px; color: var(--soft); font-size: 0.93em; }
  section { border-top: 1px solid var(--line); }
  .head { display: flex; align-items: center; gap: 1px; padding: 3px 4px 3px 8px; position: sticky; top: 0; background: var(--side); z-index: 1; }
  :global([data-theme='glass']) .head { backdrop-filter: blur(20px); }
  .name { display: flex; align-items: center; gap: 8px; min-height: 31px; }
  .c { display: grid; color: var(--faint); transition: transform 0.14s; flex: none; } .c.open { transform: rotate(90deg); }
  .n { margin-left: auto; padding: 0 6px; flex: none; } i { font-style: normal; } .a { color: var(--add); } .d { color: var(--del); }
  small { color: var(--faint); flex: none; }
  .empty, .none { color: var(--faint); margin: 0; padding: 14px 16px; }
  .pic { display: block; width: 100%; padding: 16px; background: repeating-conic-gradient(var(--raise) 0 25%, transparent 0 50%) 0 0 / 16px 16px; cursor: zoom-in; } .pic img { display: block; margin: 0 auto; max-width: 100%; max-height: 340px; min-width: 32px; }
</style>
