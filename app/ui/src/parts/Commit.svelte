<script lang="ts">
  import { untrack } from 'svelte';
  import { app, base, home, many } from '../lib/store.svelte';
  import type { Changes, CopyState, Repo } from '../lib/types';
  import AutoPush from './AutoPush.svelte';
  import Icon from './Icon.svelte';
  import Wait from './Wait.svelte';
  /** `data` is what the pane shows. It changes whenever files may have changed. */
  let { data }: { data: Changes | null } = $props();
  const id = app.meta!.id;
  let repo = $state.raw<Repo | null>(null);
  let copy = $state.raw<CopyState | null>(null);
  let card = $state<'commit' | 'push' | 'auto' | 'merge' | 'conflict' | null>(null);
  $effect(() => { if (app.pushCard && auto) ((card = 'auto'), (app.pushCard = false)); });
  let busy = $state('');
  let message = $state('');
  let own = $state.raw(new Map<string, string | null>());
  let ticks = $state<Record<string, boolean>>({});
  let more = $state(false);
  let conflicts = $state<string[]>([]);
  let page = $state('');
  /** The branch the user was asked about. */
  let shown = $state('');
  const live = $derived(app.now);
  const running = $derived(live.running);
  /** Set when the commits of this project go out by themselves. Those of a copy only do once they are merged. */
  const auto = $derived(copy ? undefined : app.upload(app.meta!.project));
  $effect(() => {
    void [data, running, auto?.at, auto?.error, !auto];
    load();
  });
  async function load() {
    const r = await app.do<{ repo: Repo | null; copy: CopyState | null }>('repo', { id });
    if (r) ((repo = r.repo), (copy = r.copy));
  }
  const files = $derived(repo?.files ?? []);
  const mine = $derived(files.filter((f) => own.has(f.path)));
  const rest = $derived(files.filter((f) => !own.has(f.path)));
  const chosen = $derived(files.filter((f) => ticks[f.path] ?? own.get(f.path) === null).map((f) => f.path));
  const target = $derived(copy?.target ?? 'the project');

  // The card can be open while Ghost works. What it changed by the end belongs to this session, too.
  $effect(() => {
    if (!running) untrack(() => card === 'commit' && !busy && whose());
  });
  async function whose() {
    const d = await app.changes();
    own = new Map(d.files.map((f) => [f.path, f.mixed]));
  }

  /** Files of this session are ticked, unless they also hold somebody else's work. */
  async function start() {
    busy = 'open';
    await whose();
    await load();
    ticks = {};
    more = !files.some((f) => own.has(f.path));
    busy = '';
    card = 'commit';
  }
  async function act<T>(name: string, args: Record<string, unknown> = {}): Promise<{ v: T } | undefined> {
    busy = name;
    const v = await app.do<T>(name, { id, ...args });
    busy = '';
    load();
    return v === undefined ? undefined : { v };
  }
  async function write() {
    const r = await act<string>('suggest_commit', { paths: chosen });
    if (r) message = r.v;
  }
  async function commit() {
    const n = chosen.length;
    const r = await act<string>('commit', { paths: chosen, message });
    if (r) ((message = ''), (card = null), app.say(`Committed ${many(n, 'file')} as ${r.v}.`));
  }
  /** Ghost may have committed since the last look. */
  async function offer() {
    await load();
    if (repo?.ahead && repo.branch) ((shown = repo.branch), (card = 'push'));
  }
  async function push() {
    const r = await act<string | null>('push', { branch: shown });
    card = null;
    if (r) ((page = r.v ?? ''), app.say(`Pushed to ${repo?.remote ?? 'the remote'}.`));
  }
  async function pull() {
    const r = await act<number>('pull');
    if (r) app.say(`Took over ${many(r.v, 'commit')} from ${repo?.upstream ?? 'the remote'}.`);
  }
  async function merge() {
    const r = await act<{ into: string; conflicts: string[] }>('merge_copy');
    card = null;
    if (!r) return;
    if (r.v.conflicts.length) ((conflicts = r.v.conflicts), (card = 'conflict'));
    else app.say(`Merged into ${r.v.into}.`);
  }
  async function resolve() {
    card = null;
    await app.send(`Your branch and \`${target}\` changed the same places in ${conflicts.join(', ')}, so it can't be merged yet. Merge \`${target}\` into your branch here in the copy, resolve the conflicts so that both changes keep working, check the result and commit the merge.`, []);
  }
  const grab = (n: HTMLElement) => n.focus();
</script>

<svelte:window onkeydown={(e) => { if (e.key === 'Escape' && card && !busy) card = null; }} />
{#if repo}
  <div class="git">
    {#if card === 'commit'}
      <div class="card">
        <div class="files">
          {#each more ? [...mine, ...rest] : mine as f (f.path)}
            <label><input type="checkbox" checked={chosen.includes(f.path)} disabled={!!busy} onchange={(e) => (ticks[f.path] = e.currentTarget.checked)} /><span class="grow"><span class="mono">{f.path}</span>{#if f.new}<small>new</small>{/if}
              {#if own.get(f.path)}<small class="why">{own.get(f.path)}</small>{:else if !own.has(f.path)}<small>not from this session</small>{/if}</span></label>
          {:else}<p>Nothing is left to commit.</p>{/each}
        </div>
        {#if rest.length && !more}<button class="btn small quiet" onclick={() => (more = true)}>{many(rest.length, 'other changed file')} {rest.length === 1 ? 'stays' : 'stay'} uncommitted</button>{/if}
        <textarea class="field" rows="3" placeholder="Commit message" aria-label="Commit message" bind:value={message} disabled={!!busy} use:grab spellcheck="false" onkeydown={(e) => { if (e.key === 'Enter' && e.ctrlKey && message.trim() && chosen.length && !busy && !running) commit(); }}></textarea>
        <div class="acts">
          <button class="btn small main" disabled={!message.trim() || !chosen.length || !!busy || running} onclick={commit}>{busy === 'commit' ? 'Committing' : `Commit ${many(chosen.length, 'file')}`}</button>
          <button class="btn small" disabled={!chosen.length || !!busy || !app.hasKey} onclick={write}>{busy === 'suggest_commit' ? 'Writing' : 'Write it for me'}</button>
          <span class="grow"></span><button class="btn small quiet" disabled={!!busy} onclick={() => (card = null)}>Cancel</button>
        </div>
        <Wait />
      </div>
    {:else if card === 'push'}
      <div class="card"><p>Push {many(repo.ahead, 'commit')} from {shown} to {repo.upstream ?? repo.remote}? Others with access to it can see {repo.ahead === 1 ? 'it' : 'them'} then.</p>
        <div class="acts"><button class="btn small main" disabled={!!busy} onclick={push}>{busy === 'push' ? 'Pushing' : 'Push'}</button><button class="btn small quiet" disabled={!!busy} onclick={() => (card = null)}>Cancel</button></div>
        {#if !copy && !auto && repo.remote}<div class="or"><AutoPush remote={repo.remote} changed={() => (card = 'auto')} /></div>{/if}</div>
    {:else if card === 'auto' && repo.remote}
      <div class="card"><AutoPush remote={repo.remote} /><div class="acts">{#if repo.ahead && auto?.who === 'agent' && !auto.next}<button class="btn small quiet back" onclick={offer}>Push {repo.ahead} as they are…</button>{/if}<span class="grow"></span><button class="btn small quiet" onclick={() => (card = null)}>Close</button></div></div>
    {:else if card === 'merge' && copy}
      <div class="card"><p>Merge {many(copy.ahead, 'commit')} into {target}? This changes the files in {base(home(app.meta!))}.</p>
        <div class="acts"><button class="btn small main" disabled={!!busy || running} onclick={merge}>{busy === 'merge_copy' ? 'Merging' : 'Merge'}</button><button class="btn small quiet" disabled={!!busy} onclick={() => (card = null)}>Cancel</button></div><Wait /></div>
    {:else if card === 'conflict'}
      <div class="card"><p>Nothing was merged. This session and {target} changed the same places in <span class="mono">{conflicts.join(', ')}</span>.</p>
        <div class="acts"><button class="btn small main" disabled={running} onclick={resolve}>Let Ghost resolve it</button><button class="btn small quiet" onclick={() => (card = null)}>Close</button></div><Wait /></div>
    {/if}
    <div class="line">
      <Icon name="branch" size={14} /><span class="mono cut">{repo.branch ?? 'no branch'}</span>
      <span class="grow cut state">{repo.busy ? `A ${repo.busy} is unfinished` : files.length ? `${files.length} uncommitted` : 'all committed'}{repo.behind ? `, ${repo.behind} behind` : ''}</span>
      {#if page}<button class="btn small quiet" onclick={() => (page.includes('//github.com/') ? app.showStage('github') : app.do('open_link', { url: page }))}>Open a pull request</button>{/if}
      {#if !card && !repo.busy}
        {#if files.length}<button class="btn small" disabled={!!busy} onclick={start}>Commit…</button>{/if}
        {#if copy?.ahead && copy.target}<button class="btn small" disabled={!!busy || !!files.length} title={files.length ? 'Commit the changes first' : undefined} onclick={() => (card = 'merge')}>Merge into {copy.target}</button>{/if}
        {#if repo.behind && !repo.ahead}<button class="btn small quiet" disabled={running || !!busy} title={`Take over the new commits from ${repo.upstream}`} onclick={pull}>{busy === 'pull' ? 'Pulling' : `Pull ${repo.behind}`}</button>{/if}
        {#if auto && repo.remote}<button class="btn small quiet auto" class:held={auto.error && auto.who !== 'later'} onclick={() => (card = 'auto')}><i></i>{auto.busy ? 'Pushing' : auto.error ? (auto.who === 'later' ? 'Waiting to push' : 'Not pushed') : repo.ahead ? `${repo.ahead} to push` : 'Auto-push'}</button>
        {:else if repo.remote && repo.branch && repo.ahead}<button class="btn small quiet" disabled={!!busy} onclick={offer}>Push {repo.ahead}</button>{/if}
      {/if}
    </div>
    {#if !card && !repo.busy && repo.behind && !repo.ahead && running}<div class="under"><Wait /></div>{/if}
  </div>
{/if}

<style>
  .git { border-top: 1px solid var(--line-strong); flex: none; background: var(--bg); }
  .line { display: flex; align-items: center; gap: 7px; min-height: 45px; padding: 0 12px 0 14px; color: var(--soft); }
  .line .mono { color: var(--text); max-width: 45%; } .line :global(svg) { flex: none; }
  .state { color: var(--faint); min-width: 40px; }
  .under { padding: 0 12px 8px 14px; margin-top: -10px; }
  .card { padding: 12px 12px 4px 14px; }
  .files { max-height: 190px; overflow-y: auto; margin-bottom: 8px; }
  label { display: flex; align-items: flex-start; gap: 9px; padding: 3px 0; overflow-wrap: anywhere; }
  input { accent-color: var(--soft); margin: 4px 0 0; flex: none; }
  small { color: var(--faint); margin-left: 8px; } .why { display: block; margin: 0; color: var(--warn); }
  textarea { margin-top: 2px; }
  .card > .btn { margin-left: -9px; }
  .or { margin-top: 12px; padding: 12px 0 8px; border-top: 1px solid var(--line); } .back { margin-left: -9px; }
  .auto { display: inline-flex; align-items: center; gap: 7px; } .auto i { width: 7px; height: 7px; border-radius: 50%; background: var(--add); flex: none; } .held { color: var(--warn); } .held i { background: var(--warn); border-radius: 2px; }
  .acts { display: flex; gap: 6px; margin: 9px 0 4px; }
  p { margin: 0; color: var(--soft); overflow-wrap: anywhere; }
</style>
