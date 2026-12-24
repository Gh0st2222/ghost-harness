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
  const last = $derived(turns.at(-1)?.id ?? null);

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
  const clean = $derived(data?.files.filter((f) => !f.mixed).map((f) => f.path) ?? []);
  const isOpen = (p: string) => open[p] ?? (data!.files.length <= 6);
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
<div class="files">
  {#if stray.length}
    <section class="stray"><b>Comments on files that aren’t shown here</b>
      {#each stray as n (n.id)}<div><span class="grow"><span class="mono">{n.file}</span> {n.text}</span><button class="icon" aria-label="Discard this comment" onclick={() => review(n.file).remove(n.id)}><Icon name="close" size={13} /></button></div>{/each}
    </section>
  {/if}
  {#if data}
    {@const notes = gaps(data)}
    {#each notes as n}<p class="empty">{n}</p>{/each}
    {#if !data.files.length && !notes.length}<p class="empty">No files have changed{app.stageTurn ? ' in this turn' : ' in this session'}.</p>{/if}
  {/if}
  {#each data?.files ?? [] as f (f.path)}
    <section>
      <div class="head">
        <button class="grow name" onclick={() => (open[f.path] = !isOpen(f.path))} aria-expanded={isOpen(f.path)}>
          <span class="c" class:open={isOpen(f.path)}><Icon name="right" size={13} /></span>
          <span class="mono cut">{f.path}</span>
          {#if f.kind !== 'modified'}<small>{f.kind === 'added' ? 'new' : f.kind}</small>{/if}
          {#if notes.some((n) => n.file === f.path)}<small class="has">{many(notes.filter((n) => n.file === f.path).length, 'comment')}</small>{/if}
          {#if f.added || f.removed}<span class="mono n"><i class="a">+{f.added}</i> <i class="d">−{f.removed}</i></span>{/if}
        </button>
        <button class="icon" title="Comment on this file" aria-label="Comment on this file" onclick={() => ((open[f.path] = true), review(f.path).write({ id: crypto.randomUUID(), line: 0, old: false, code: '', text: '' }))}><Icon name="comment" size={14} /></button>
        {#if sure === f.path}<button class="btn small danger" onclick={() => undo([f.path])}>{f.mixed ? 'Undo everything in it' : 'Undo'}</button><button class="btn small quiet" onclick={() => (sure = '')}>Keep</button>
        {:else if !live.running}<button class="icon" title="Undo the changes to this file" aria-label="Undo the changes to this file" onclick={() => (sure = f.path)}><Icon name="undo" size={14} /></button>{/if}
        <button class="icon" title="Show in Explorer" aria-label="Show in Explorer" onclick={() => app.do('open_path', { path: app.meta!.project + '\\' + f.path.replace(/\//g, '\\') })}><Icon name="folder" size={14} /></button>
      </div>
      {#if f.mixed}<p class="mix">{f.mixed}. Undo takes that back as well.</p>{/if}
      {#if isOpen(f.path)}
        {@const p = patches.get(f.path)}
        {#if pictured(f)}{#key p}{#await see(f.path) then s}<button class="seen" aria-label="Enlarge picture" onclick={() => (app.zoom = { src: s.url, path: s.path })}><img src={s.url} alt={f.path} /></button>{:catch}<p class="none">The picture can’t be shown</p>{/await}{/key}{/if}
        {#if p?.includes('@@') || review(f.path).notes.length || draft?.file === f.path}<Diff patch={p ?? ''} review={review(f.path)} />{/if}
        {#if !p?.includes('@@') && !pictured(f)}<p class="none">{p?.includes('Binary') ? 'Binary file' : 'No text to show'}</p>{/if}
      {/if}
    </section>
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
  .seg { display: flex; border: 1px solid var(--line-strong); border-radius: 7px; overflow: hidden; }
  .seg button { height: 27px; padding: 0 11px; color: var(--soft); font-size: 0.93em; }
  .seg .on { background: var(--press); color: var(--text); }
  .files { flex: 1; overflow-y: auto; }
  .mix { margin: 0; padding: 0 14px 8px 36px; color: var(--soft); font-size: 0.93em; }
  section { border-top: 1px solid var(--line); }
  .head { display: flex; align-items: center; gap: 1px; padding: 3px 8px 3px 8px; position: sticky; top: 0; background: var(--side); z-index: 1; }
  :global([data-theme='glass']) .head { backdrop-filter: blur(20px); }
  .name { display: flex; align-items: center; gap: 8px; min-height: 31px; }
  .c { display: grid; color: var(--faint); transition: transform 0.14s; flex: none; } .c.open { transform: rotate(90deg); }
  .n { margin-left: auto; padding: 0 6px; flex: none; } i { font-style: normal; } .a { color: var(--add); } .d { color: var(--del); }
  small { color: var(--faint); flex: none; }
  .empty, .none { color: var(--faint); margin: 0; padding: 14px 16px; }
  .seen { display: block; width: 100%; padding: 16px; background: repeating-conic-gradient(var(--raise) 0 25%, transparent 0 50%) 0 0 / 16px 16px; cursor: zoom-in; } .seen img { display: block; margin: 0 auto; max-width: 100%; max-height: 340px; min-width: 32px; }
</style>
