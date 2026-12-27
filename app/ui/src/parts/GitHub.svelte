<script lang="ts" module>
  import type { Hub, Issue, Pull } from '../lib/types';
  /** The last known state of each project, so the tab isn't empty while GitHub is asked again. */
  const known = new Map<string, { hub: Hub | null; pulls: Pull[] | null; issues: Issue[] }>();
</script>

<script lang="ts">
  import { untrack } from 'svelte';
  import { app, base, home, many } from '../lib/store.svelte';
  import AutoPush from './AutoPush.svelte';
  import Icon from './Icon.svelte';
  import Wait from './Wait.svelte';
  const id = app.meta!.id;
  const project = app.meta!.project;
  let hub = $state.raw<Hub | null>(known.get(project)?.hub ?? null);
  let pulls = $state.raw<Pull[] | null>(known.get(project)?.pulls ?? null);
  let issues = $state.raw<Issue[]>(known.get(project)?.issues ?? []);
  let busy = $state('');
  let loading = $state(false);
  let find = $state('');
  let list = $state<'pulls' | 'issues'>('pulls');
  let form = $state(false);
  let title = $state('');
  let body = $state('');
  let draft = $state(false);
  let into = $state('');
  let name = $state(base(home(app.meta!)).trim().replace(/[^\w.-]+/g, '-'));
  let secret = $state(true);
  let sure = $state(false);
  let follow = $state(true);
  const running = $derived(app.now.running);
  const here = $derived(hub?.here ?? null);
  const signed = $derived(!!hub?.installed && hub.user !== null);

  let gone = false;
  async function load(fetch = false) {
    if (loading) return;
    loading = true;
    const h = await app.do<Hub | null>('github', { id, fetch });
    if (h !== undefined && !gone) hub = h;
    if (hub?.name && signed && !hub.trouble) {
      const l = await app.do<{ pulls: Pull[]; issues: Issue[] }>('github_lists', { id });
      if (l && !gone) ((pulls = l.pulls), (issues = l.issues));
    }
    if (!gone) known.set(project, { hub, pulls, issues });
    loading = false;
  }
  // Asked again when the agent is done, now and then, and more often while checks run.
  $effect(() => {
    void running;
    untrack(() => load(true));
  });
  const waiting = $derived(!!here?.checks.some((c) => c.state === 'run'));
  $effect(() => {
    const t = setInterval(() => document.hasFocus() && load(), waiting ? 15_000 : 60_000);
    return () => clearInterval(t);
  });
  $effect(() => () => void (gone = true));

  const others = $derived((pulls ?? []).filter((p) => p.number !== here?.number));
  const match = (x: { title: string; number: number }) => `${x.number} ${x.title}`.toLowerCase().includes(find.trim().toLowerCase());
  const bad = $derived(here?.checks.filter((c) => c.state === 'bad') ?? []);
  const order = { bad: 0, run: 1, ok: 2, skip: 3 };
  const checks = $derived([...(here?.checks ?? [])].sort((a, b) => order[a.state] - order[b.state]));
  let every = $state(false);
  const how = (p: Pull) => (p.state !== 'open' ? p.state : p.draft ? 'draft' : { approved: 'approved', changes: 'changes requested', waiting: 'waiting for review', '': 'open' }[p.review]);
  function ago(at: string) {
    const m = Math.max(0, (Date.now() - +new Date(at)) / 60_000);
    return m < 60 ? `${Math.max(1, Math.round(m))} min ago` : m < 1440 ? `${Math.round(m / 60)} h ago` : `${Math.round(m / 1440)} d ago`;
  }
  const link = (url: string) => app.do('open_link', { url });
  const ask = (text: string) => (app.draft = { text });
  async function send(text: string) {
    if (!app.hasKey) return ((app.section = 'account'), void (app.dialog = 'settings'));
    await app.send(text, []);
  }
  async function act<T>(what: string, args: Record<string, unknown>): Promise<T | undefined> {
    busy = what;
    const v = await app.do<T>(what, { id, ...args });
    busy = '';
    return v;
  }
  async function write() {
    const r = await act<[string, string]>('suggest_pull', { base: into });
    if (r) [title, body] = r;
  }
  async function create() {
    const url = await act<string>('create_pull', { title, body, base: into, draft });
    if (!url) return;
    ((form = false), (title = body = ''));
    app.say('The pull request is open.');
    load();
  }
  async function publish() {
    sure = false;
    if (!(await act<string>('publish', { name, private: secret }))) return;
    if (follow && !app.meta?.copy) {
      const s = await act<typeof app.settings>('set_auto_push', { on: true });
      if (s) app.settings = s;
    }
    app.say('Your project is on GitHub.');
    load();
  }
  /** Puts a command into the terminal. The user starts it. */
  function terminal(text: string) {
    app.typed = text;
    app.showStage('terminal');
  }
</script>

{#snippet mark(s: string)}<i class="st {s}" title={{ ok: 'Passed', bad: 'Failed', run: 'Running', skip: 'Skipped' }[s]}></i>{/snippet}

<div class="hub">
  {#if !hub}
    <div class="nothing"><p>{loading ? 'Asking GitHub' : 'This folder isn’t in a Git repository.'}</p></div>
  {:else if !hub.installed}
    <div class="nothing"><p><b>GitHub’s own tool is missing</b>Ghost works with GitHub through <span class="mono">gh</span>, the official program from GitHub. It keeps your sign-in, so Ghost never sees your password.
      <span class="line"><button class="btn small main" onclick={() => terminal('winget install --id GitHub.cli -e')}>Install it in the terminal</button><button class="btn small quiet" onclick={() => link('https://cli.github.com')}>Read about it</button></span>
      <small>The command waits there until you press Enter. Restart Ghost afterwards, so it finds the new program.</small></p></div>
  {:else if hub.user === null}
    <div class="nothing"><p><b>Sign in to GitHub</b>You sign in on GitHub’s own page in your browser.
      <span class="line"><button class="btn small main" onclick={() => terminal('gh auth login --hostname github.com --git-protocol https --web')}>Sign in through the terminal</button><button class="btn small quiet" onclick={() => load()}>I’m signed in</button></span>
      <small>The command waits there until you press Enter. Then it shows a code to enter on the page.</small></p></div>
  {:else if !hub.name}
    <div class="nothing">{#if hub.remote}<p><b>This project isn’t on GitHub</b>Its remote is somewhere else. Committing, pulling and pushing work all the same, under Changes.</p>
      {:else}<div class="pub"><b>Put this project on GitHub</b>
        <label>Name<input class="field" bind:value={name} spellcheck="false" maxlength="100" disabled={!!busy} /></label>
        <div class="seg"><button class:on={secret} aria-pressed={secret} onclick={() => ((secret = true), (sure = false))}>Private</button><button class:on={!secret} aria-pressed={!secret} onclick={() => ((secret = false), (sure = false))}>Public</button></div>
        <p>{secret ? 'Only you and people you invite can see it.' : 'Everyone can see it, with every file and every version you committed. Check that no password or key is in there.'} It goes to the account {hub.user || 'you’re signed in with'}.</p>
        {#if !app.meta?.copy}<button class="check" role="switch" aria-checked={follow} disabled={!!busy} onclick={() => (follow = !follow)}><i class="sw" class:on={follow}></i><span><b>Auto-push</b><small>Later commits follow by themselves, and Ghost commits finished work without asking</small></span></button>{/if}
        {#if sure}<div class="line"><button class="btn small main" disabled={!!busy} onclick={publish}>Publish everything to everyone</button><button class="btn small quiet" onclick={() => (sure = false)}>Cancel</button></div>
        {:else}<div class="line"><button class="btn small main" disabled={!!busy || !name.trim()} onclick={() => (secret ? publish() : (sure = true))}>{busy ? 'Publishing' : 'Publish'}</button></div>{/if}
      </div>{/if}</div>
  {:else}
    <div class="top"><button class="repo cut" title="Open on GitHub" onclick={() => link(`https://github.com/${hub!.name}`)}>{hub.name}</button>{#if hub.private}<small>private</small>{/if}<span class="grow"></span>
      <button class="icon" class:turn={loading} aria-label="Ask GitHub again" title="Ask GitHub again" onclick={() => load(true)}><Icon name="reload" size={14} /></button></div>
    {#if hub.trouble}<p class="bad">{hub.trouble}</p>{/if}
    {#if !app.meta?.copy}<div class="auto"><AutoPush remote={`GitHub`} everyone={!hub.private} /></div>{/if}
    <section>
      {#if here}
        <div class="head"><button class="grow t" title="Open on GitHub" onclick={() => link(here.url)}><b>{here.title}</b> <span class="no">#{here.number}</span></button></div>
        <p class="sub"><span class="tag {here.state} {here.review}">{how(here)}</span><span class="mono cut">{here.branch}</span> into <span class="mono">{here.base}</span></p>
        {#if here.conflicts}<div class="need"><span class="grow">It conflicts with {here.base}.</span><button class="btn small" disabled={running} onclick={() => send(`The pull request #${here.number} of this branch conflicts with \`${here.base}\`. Fetch it, merge \`${here.base}\` into this branch, resolve the conflicts so that both changes keep working, check the result and commit the merge. Don't push yet.`)}>Let Ghost resolve it</button></div>{/if}
        {#if bad.length}<div class="need"><span class="grow">{many(bad.length, 'check')} failed.</span><button class="btn small" disabled={running} onclick={() => send(`These checks fail on the pull request #${here.number} of this branch:\n\n${bad.map((c) => `- ${c.name}${c.url ? ` (${c.url})` : ''}`).join('\n')}\n\nRead their logs, find the cause and fix it here. Run the same check locally if that's possible, and commit the fix. Don't push yet.`)}>Let Ghost fix it</button></div>{/if}
        {#if here.comments}<div class="need"><span class="grow">{many(here.comments, 'comment')} from others.</span><button class="btn small" disabled={running} onclick={() => ask(`Read the reviews and comments on the pull request #${here.number} of this branch, including the ones on single lines. List what they ask for, make the changes you agree with and tell me where you don't. Don't answer on GitHub and don't push yet.`)}>Go through them</button></div>{/if}
        {#if here.conflicts || bad.length || here.comments}<Wait />{/if}
        {#if checks.length}
          <div class="checks">{#each every ? checks : checks.slice(0, 6) as c}<button class="row" disabled={!c.url} onclick={() => link(c.url)}>{@render mark(c.state)}<span class="grow cut">{c.name}</span></button>{/each}</div>
          {#if checks.length > 6 && !every}<button class="btn small quiet" onclick={() => (every = true)}>Show all {checks.length} checks</button>{/if}
        {/if}
      {:else if form}
        <div class="form">
          <label>Title<input class="field" bind:value={title} maxlength="200" disabled={!!busy} /></label>
          <label>Description<textarea class="field" rows="7" bind:value={body} disabled={!!busy}></textarea></label>
          <div class="line"><label class="into">Into<input class="field mono" bind:value={into} spellcheck="false" disabled={!!busy} /></label>
            <button class="check" role="switch" aria-checked={draft} onclick={() => (draft = !draft)}><i class="sw" class:on={draft}></i>Draft</button></div>
          <div class="line"><button class="btn small main" disabled={!title.trim() || !into.trim() || !!busy || running} onclick={create}>{busy === 'create_pull' ? 'Opening' : 'Push and open'}</button>
            <button class="btn small" disabled={!!busy || !app.hasKey || !into.trim()} onclick={write}>{busy === 'suggest_pull' ? 'Writing' : 'Write it for me'}</button><span class="grow"></span>
            <button class="btn small quiet" disabled={!!busy} onclick={() => (form = false)}>Cancel</button></div>
          <Wait />
          <p class="sub">{hub.private ? 'People with access to the repository can read it.' : 'Everyone can read it.'}</p>
        </div>
      {:else if !hub.branch || hub.branch === hub.base}
        <div class="need plain"><span class="grow">{hub.branch ? `You’re on ${hub.base}.` : 'No branch is checked out.'} A pull request starts from a branch of its own.</span><button class="btn small" onclick={() => ask(`Move my work that isn't on \`origin/${hub!.base}\` yet to a new branch with a fitting name, with its uncommitted changes. Leave \`${hub!.base}\` as it is on GitHub. Don't push.`)}>Make a branch</button></div>
      {:else}
        <div class="need plain"><span class="grow">This branch has no pull request.</span><button class="btn small" onclick={() => ((form = true), (into ||= hub!.base))}>Open one…</button></div>
      {/if}
    </section>
    <div class="pick"><div class="seg"><button class:on={list === 'pulls'} aria-pressed={list === 'pulls'} onclick={() => (list = 'pulls')}>Pull requests {others.length || ''}</button><button class:on={list === 'issues'} aria-pressed={list === 'issues'} onclick={() => (list = 'issues')}>Issues {issues.length || ''}</button></div>
      <input class="field grow" bind:value={find} placeholder="Find" aria-label="Find in the list" spellcheck="false" /></div>
    <div class="list">
      {#if list === 'pulls'}
        {#each others.filter(match) as p (p.number)}
          <div class="item"><button class="grow t" title="Open on GitHub" onclick={() => link(p.url)}><span>{p.title}</span> <span class="no">#{p.number}</span><small>{p.author}, {how(p)}, {ago(p.updated)}</small></button>
            <button class="btn small quiet" onclick={() => ask(`Review the pull request #${p.number}, “${p.title}”. Read its description and its diff, check the parts of the code it touches, and tell me what is wrong or risky, the most important first. Don't post anything on GitHub.`)}>Review</button></div>
        {:else}<p class="sub">{pulls === null ? 'Asking GitHub' : find ? 'None has that in its title.' : 'No other pull request is open.'}</p>{/each}
      {:else}
        {#each issues.filter(match) as i (i.number)}
          <div class="item"><button class="grow t" title="Open on GitHub" onclick={() => link(i.url)}><span>{i.title}</span> <span class="no">#{i.number}</span><small>{[i.author, ...i.labels, ago(i.updated)].join(', ')}</small></button>
            <button class="btn small quiet" onclick={() => ask(`Work on the issue #${i.number}, “${i.title}”. Read it with its comments first, and tell me if something in it is unclear before you change code. Don't answer on GitHub.`)}>Work on it</button></div>
        {:else}<p class="sub">{pulls === null ? 'Asking GitHub' : find ? 'None has that in its title.' : 'No issue is open.'}</p>{/each}
      {/if}
    </div>
  {/if}
</div>

<style>
  .hub { flex: 1; min-height: 0; overflow-y: auto; }
  .nothing { height: 100%; display: grid; place-items: center; padding: 24px; } .nothing p { max-width: 350px; color: var(--faint); margin: 0; text-wrap: pretty; } .nothing > p > b, .pub > b { display: block; color: var(--text); font-weight: 600; margin-bottom: 4px; }
  .nothing .line { display: flex; margin: 14px 0 10px; } .nothing small { display: block; }
  .pub { width: 100%; max-width: 350px; } .pub p { margin: 10px 0; }
  .line { display: flex; align-items: center; gap: 6px; }
  .top { display: flex; align-items: center; gap: 8px; min-height: 45px; padding: 0 10px 0 14px; } .repo { font-weight: 600; } .repo:hover, .t:hover > :first-child { text-decoration: underline; text-underline-offset: 3px; }
  small { color: var(--faint); font-size: 0.93em; }
  section { padding: 13px 14px 14px; border-block: 1px solid var(--line); }
  .t { user-select: none; } .t b { font-weight: 600; } .t small { display: block; margin-top: 1px; } .no { color: var(--faint); }
  .sub { display: flex; align-items: center; gap: 6px; margin: 5px 0 0; color: var(--faint); font-size: 0.93em; } .sub .mono { color: var(--soft); }
  .tag { padding: 1px 8px; border-radius: 20px; border: 1px solid var(--line-strong); color: var(--soft); white-space: nowrap; } .tag.approved, .tag.merged { color: var(--add); } .tag.changes, .tag.closed { color: var(--del); }
  .need { display: flex; align-items: center; gap: 10px; margin-top: 10px; padding: 7px 8px 7px 12px; border-radius: var(--radius); background: var(--raise); } .need.plain { margin: 0; padding: 0; background: none; color: var(--soft); }
  .checks { margin: 9px -9px 0; } .checks .row { min-height: 28px; padding-block: 2px; } .checks .row:disabled { opacity: 1; }
  .st { width: 8px; height: 8px; border-radius: 50%; border: 1.5px solid var(--faint); flex: none; } .st.ok { background: var(--add); border-color: var(--add); } .st.bad { background: var(--danger); border-color: var(--danger); border-radius: 2px; } .st.run { border-color: var(--warn); }
  .bad { margin: 0; padding: 0 14px 12px; color: var(--danger); } .st.bad { padding: 0; }
  label { display: block; font-weight: 550; margin-bottom: 11px; } label .field { font-weight: 400; margin-top: 5px; } .into { display: flex; align-items: center; gap: 8px; } .into .field { width: 150px; margin: 0; } .form .line { margin-top: 4px; } .form .line label { margin: 0 12px 0 0; } .form .line + .line { margin-top: 13px; }
  .check { display: flex; align-items: center; gap: 9px; } .pub .check { align-items: flex-start; gap: 11px; text-align: left; margin: 2px 0 14px; } .pub .check .sw { margin-top: 2px; } .pub .check b { font-weight: 550; } .pub .check small { display: block; }
  .auto { padding: 2px 14px 14px; }
  .pick { display: flex; align-items: center; gap: 9px; padding: 11px 12px 9px 14px; } .pick .field { height: 29px; min-width: 60px; }
  .seg { display: inline-flex; border: 1px solid var(--line-strong); border-radius: 7px; overflow: hidden; flex: none; } .seg button { height: 27px; padding: 0 11px; color: var(--soft); font-size: 0.93em; } .seg .on { background: var(--press); color: var(--text); }
  .list { padding: 0 5px 14px; } .list > .sub { padding: 4px 9px; }
  .item { display: flex; align-items: center; gap: 6px; padding: 7px 4px 7px 9px; border-radius: 7px; } .item:hover { background: var(--hover); } .item .t { overflow-wrap: anywhere; line-height: 1.4; }
  .turn :global(svg) { animation: turn 0.9s linear infinite; } @keyframes turn { to { transform: rotate(360deg); } }
  @media (prefers-reduced-motion: reduce) { .turn :global(svg) { animation: none; opacity: 0.5; } }
</style>
