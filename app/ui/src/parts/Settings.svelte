<script lang="ts">
  import { app, base, effortNames, modes, money, nearest, tokens, home } from '../lib/store.svelte';
  import Connect from './Connect.svelte';
  import Icon from './Icon.svelte';
  import ModelPick from './ModelPick.svelte';
  import Storage from './Storage.svelte';
  import type { ProMe } from '../lib/types';
  const s = $derived(app.settings);
  const working = $derived(app.sessions.some((x) => x.running));
  const u = $derived(app.update);
  /** What belongs together stands together. */
  const parts = [
    [['account', 'Models and accounts'], ['look', 'General'], ['updates', 'Updates']],
    [['agent', 'How Ghost works'], ['computer', 'Browser and apps'], ['rights', 'Permissions']],
    [['memory', 'Memory'], ['guides', 'Guides'], ['servers', 'MCP servers']],
    [['storage', 'Storage'], ['copy', 'Second copy'], ['keys', 'Shortcuts']],
  ];
  const save = () => app.save();
  const c = $derived(app.spare);
  const when = (ts: number) => { const d = new Date(ts), t = d.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' }); return d.toDateString() === new Date().toDateString() ? `today at ${t}` : `${d.toLocaleDateString()} at ${t}`; };
  async function chooseCopy() {
    const { open } = await import('@tauri-apps/plugin-dialog');
    const to = await open({ directory: true, title: 'Choose a folder for the second copy' });
    if (typeof to === 'string') setCopy(to);
  }
  async function setCopy(folder: string) {
    const r = await app.do<typeof app.settings>('set_spare', { folder });
    if (r) app.settings = r;
  }
  const model = $derived(app.model(s.model));
  let find = $state('');
  let user = $state<string | null>(null);
  let proj = $state<string | null>(null);
  const where = $derived(app.meta ? home(app.meta) : app.project);
  let mcp = $state(JSON.stringify(app.settings.mcp, null, 2));
  let spent = $state<number[] | null>(null);
  const pro = $derived(app.pro);
  /** The signed-in Pro account, when there is one. */
  const acct = $derived(app.acct);
  let pair = $state('');
  /** The browser Ghost would copy, and whether its sign-ins come along. */
  let br = $state<{ name: string; signed: boolean; trouble: string | null } | null>(null);
  let mcpBad = $state('');
  let status = $state<any[] | null>(null);
  const pct = (used: number, limit: number) => (limit > 0 ? Math.min(100, Math.round((used / limit) * 100)) : 0);
  /** How much of a limit is used, as a percentage: what users see instead of money. */
  const share = (used: number, limit: number) => { const p = pct(used, limit); return used > 0 && p === 0 ? '<1%' : `${p}%`; };
  const day = (iso: string) => { const d = new Date(iso); return isNaN(d.getTime()) ? '' : d.toLocaleDateString([], { day: 'numeric', month: 'short' }); };
  const bars = (p: ProMe): [string, number, number][] => [['5 hours', p.used_5h_usd, p.limits.five_hour_usd], ['Week', p.used_week_usd, p.limits.week_usd], ['Month', p.used_period_usd, p.limits.month_usd]];
  async function openPortal() { const url = await app.do<string>('pro_portal', { tier: null }); if (url) app.do('open_link', { url }); }
  async function addPair() { const r = await app.do<{ pair_code: string; expires_in: number }>('pro_pair_begin'); if (r) pair = `${r.pair_code.slice(0, 4)}-${r.pair_code.slice(4)}`; }
  async function signOut() {
    await app.signOutAccount();
    pair = '';
  }
  $effect(() => {
    if (app.section === 'memory' && user === null) {
      app.do<string>('memory', { project: null }).then((t) => (user = t ?? ''));
      if (where) app.do<string>('memory', { project: where }).then((t) => (proj = t ?? ''));
    }
    if (app.section === 'account') {
      if (!spent) app.do<number[]>('spent').then((x) => (spent = x ?? null));
      // Reading the connected services makes this run again when Pro is connected or disconnected.
      app.services.filter((s) => s.connected).map((s) => s.id).join(',');
      void app.loadAccount();
    }
    if (app.section === 'computer' && !br) app.do<typeof br>('your_browser').then((x) => (br = x ?? null));
    if (app.section === 'servers' && !status) app.do<any[]>('mcp_status').then((x) => (status = x ?? []));
  });
  async function saveMcp() {
    try {
      const v = JSON.parse(mcp || '{}');
      app.settings.mcp = v.mcpServers ?? v;
      mcpBad = '';
      status = null;
      await app.save();
      status = (await app.do<any[]>('mcp_status')) ?? [];
    } catch (e) {
      mcpBad = `This isn't valid JSON: ${(e as Error).message}`;
    }
  }
  const groups = $derived.by(() => {
    const q = find.toLowerCase();
    const m = new Map<string, typeof app.skills>();
    for (const k of app.skills.filter((k) => (k.name + k.description + k.category).toLowerCase().includes(q))) {
      const g = k.category || 'general';
      m.set(g, [...(m.get(g) ?? []), k]);
    }
    return [...m];
  });
  const rules = $derived(Object.entries(s.allowed_commands).flatMap(([p, l]) => l.map((c) => ({ p, c }))));
  const tools = $derived(Object.entries(s.allowed_tools).flatMap(([p, l]) => l.map((t) => ({ p, t }))));
  function dropTool(p: string, t: string) {
    s.allowed_tools[p] = s.allowed_tools[p].filter((x) => x !== t);
    save();
  }
  function dropRule(p: string, c: string) {
    s.allowed_commands[p] = s.allowed_commands[p].filter((x) => x !== c);
    save();
  }
  const grab = (n: HTMLElement) => n.focus();
</script>

{#snippet toggle(name: string, about: string, on: boolean, set: (v: boolean) => void)}
  <button class="opt" role="switch" aria-checked={on} onclick={() => (set(!on), save())}><span class="grow"><b>{name}</b><small>{about}</small></span><i class="sw" class:on></i></button>
{/snippet}
{#snippet seg(list: [string, string][], now: string, set: (v: string) => void)}
  <div class="seg">{#each list as [id, name]}<button class:on={now === id} aria-pressed={now === id} onclick={() => (set(id), save())}>{name}</button>{/each}</div>
{/snippet}

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div class="veil" onclick={(e) => e.target === e.currentTarget && (app.dialog = null)}>
  <div class="float card" role="dialog" aria-label="Settings">
    <nav>
      <h1>Settings</h1>
      {#each parts as group}<div>{#each group as [id, name]}<button class="row" class:on={app.section === id} onclick={() => (app.section = id)}><span class="grow">{name}</span>{#if id === 'updates' && u.found}<i class="new" title="A new version is out"></i>{/if}</button>{/each}</div>{/each}
      <span class="grow"></span><small>Ghost {app.version}</small>
    </nav>
    <button class="icon close" use:grab aria-label="Close settings" onclick={() => (app.dialog = null)}><Icon name="close" /></button>
    <main>
      {#if app.section === 'account'}
        <h2>Services</h2>
        <Connect />
        {#if pro}
          <div class="procard">
            <div class="phead"><b>Ghost Pro · {pro.tier_name}</b>{#if acct}<small class="who">{acct.user.username || acct.user.name || acct.user.email}</small>{/if}{#if pro.status !== 'active' && pro.status !== 'canceled'}<small class="bad">{pro.status.replace('_', ' ')}</small>{/if}<span class="grow"></span>{#if acct}<button class="link" onclick={signOut}>Sign out</button>{/if}<button class="link" onclick={openPortal}>Manage subscription</button>{#if pro.upgrade_url}<button class="link" onclick={() => (app.plans = true)}>{pro.tier_key === 'maxx2' ? 'Plans' : 'Upgrade'}</button>{/if}</div>
            <div class="pbars">
              {#each bars(pro) as [name, used, limit]}
                <div class="pbar" title="{name} limit: {share(used, limit)} used"><small>{name}</small><div class="ptrack"><i class="pfill" class:phot={pct(used, limit) > 85} style="width: {pct(used, limit)}%"></i></div><small>{share(used, limit)} used</small></div>
              {/each}
            </div>
            <div class="phead"><small>{pro.cancel_at_period_end ? 'Cancels' : 'Renews'} {day(pro.period_end)} · {pro.limits.max_parallel} request{pro.limits.max_parallel === 1 ? '' : 's'} at once · {pro.limits.devices} computer{pro.limits.devices === 1 ? '' : 's'}</small><span class="grow"></span>{#if pair}<small class="ok">On the other computer: <b>I use Pro on another device</b>, then <b class="mono">{pair}</b> (10 minutes)</small>{/if}<button class="link" onclick={addPair}>Add a device</button></div>
          </div>
        {/if}
        {#if spent && spent.some((x) => x > 0)}<h2>Spent on your own services</h2>
        <div class="spent">{#each ['Today', 'Last 7 days', 'This month'] as name, i}<div><b>{money(spent[i])}</b><small>{name}</small></div>{/each}</div>
        <p class="tiny">Your own API keys and local models only — Ghost Pro turns are part of your plan and are not counted here. Without deleted sessions and other apps. The site of each service has the exact figures.</p>{/if}
        <h2>New sessions</h2>
        <div class="opt"><span class="grow"><b>Model</b><small>{#if model}{tokens(model.context)} context{model.vision ? ', sees pictures' : ', no pictures, so no computer control'}{#if model.id.startsWith('ghostpro:')}, included in Ghost Pro{:else if model.priced}, ${model.price_in} in and ${model.price_out} out per million{model.factor > 1 ? `, ${model.factor} times that right now` : ''}{/if}{:else}Not in the list of its service{/if}</small></span>
          <ModelPick end cls="btn" value={s.model} pick={(id) => ((s.model = id), save(), app.meta && app.change({ model: id }))} /></div>
      {:else if app.section === 'agent'}
        <h2>New sessions start with</h2>
        <div class="opt"><span class="grow"><b>Freedom</b><small>{modes.find((m) => m.id === s.mode)!.about}</small></span>{@render seg(modes.map((m) => [m.id, m.name === 'Full access' ? 'Full' : m.name]), s.mode, (v) => (s.mode = v as any))}</div>
        <div class="opt"><span class="grow"><b>Thinking</b><small>How long it thinks before acting</small></span>{@render seg(['low', 'high', 'max'].map((x) => [x, effortNames[x]] as [string, string]), nearest(['low', 'high', 'max'], s.effort), (v) => (s.effort = v))}</div>
        <h2>Checking its work</h2>
        {@render toggle('Last check', 'Before it finishes work it hasn’t tested, Ghost shows the model your request again and asks it to check', s.final_check, (v) => (s.final_check = v))}
        {@render toggle('Look for errors after edits', 'Tells the model right away when an edit breaks the code. TypeScript is also checked for type errors, with the compiler of the project', s.code_check, (v) => (s.code_check = v))}
        {@render toggle('Review before pushing', 'With Auto-push on, a second reader looks at new commits before they go out and tells Ghost what it found. Something serious waits for a repair, half an hour at most. Costs a few cents each time', s.push_review, (v) => (s.push_review = v))}
        <h2>Searching the web</h2>
        {@render toggle('Web search', 'Free. Ghost asks several sources, such as DuckDuckGo, Stack Overflow and Microsoft Learn, and reads the best pages', s.web_search, (v) => (s.web_search = v))}
        {#if s.web_search && s.connected.some((c) => c === 'go' || c === 'zen')}{@render toggle('Paid search as a reserve', 'When DuckDuckGo pauses Ghost or finds nothing, it also asks OpenCode’s search, at $0.01 each. Has to be switched on in the OpenCode Console too', s.paid_search, (v) => (s.paid_search = v))}{/if}
        <h2>Limits</h2>
        <label class="opt"><span class="grow"><b>Condense at</b><small>Conversation length at which old messages become notes, in tokens. Smaller costs less, larger remembers more detail</small></span><input class="field num" type="number" min="40000" max="800000" step="10000" bind:value={s.compact_at} onchange={save} /></label>
        <label class="opt"><span class="grow"><b>Command time limit</b><small>Seconds, unless the agent sets its own</small></span><input class="field num" type="number" min="10" max="1800" step="10" bind:value={s.shell_timeout} onchange={save} /></label>
      {:else if app.section === 'computer'}
        <h2>Browser</h2>
        {@render toggle('Use your browser', 'Ghost opens a second, hidden copy of the browser you use most, so pages look and behave as they do for you. Yours stays untouched. Switched off, it uses a plain one of its own', s.your_browser, (v) => ((s.your_browser = v), (br = null)))}
        {#if s.your_browser && br}<div class="opt sub"><span class="grow"><small>{#if br.trouble}{br.trouble} Ghost uses its plain one until you switch this off and on again{:else if br.name}{br.name}. {br.signed ? 'Ghost is signed in wherever you are. Saved passwords are not copied' : `${br.name} protects its sign-ins, so sign in once in Ghost’s copy where it needs that: the Browser tab shows it`}{:else}None was found, so Ghost uses its own{/if}</small></span></div>{/if}
        <h2>Programs</h2>
        {@render toggle('A screen of its own', 'Programs Ghost starts open where you don’t see them, so they can’t cover your work or take your mouse. Watch them in the Window tab', s.hidden_screen, (v) => (s.hidden_screen = v))}
        {@render toggle('Lend the real mouse without asking', 'For the few apps that ignore background input. Ghost waits until you pause, acts for a moment and puts your pointer back', s.real_input, (v) => (s.real_input = v))}
        <h2>Apps it may use without asking</h2>
        {#each s.allowed_apps as a}<div class="opt"><span class="grow mono">{a}</span><button class="btn small quiet" onclick={() => ((s.allowed_apps = s.allowed_apps.filter((x) => x !== a)), save())}>Remove</button></div>{:else}<p>None. Ghost asks the first time it wants to use an app. Password managers and Windows security screens are always off limits.</p>{/each}
      {:else if app.section === 'look'}
        <h2>Theme</h2>
        <div class="themes">
          {#each [['blood', 'Blood'], ['graphite', 'Graphite'], ['paper', 'Paper'], ['glass', 'Glass']] as [id, name]}
            <button class:on={s.theme === id} aria-pressed={s.theme === id} onclick={() => ((s.theme = id), save())}><span class="pv {id}"><i></i><i></i><em></em></span>{name}</button>
          {/each}
        </div>
        <h2>Text</h2>
        <div class="opt"><span class="grow"><b>Size</b></span>{@render seg([['13', 'Small'], ['14', 'Normal'], ['15', 'Large'], ['17', 'Larger']], String(s.text_size), (v) => (s.text_size = +v))}</div>
        <h2>While it works</h2>
        {@render toggle('Keep the computer awake', 'Windows doesn’t go to sleep while Ghost works. The screen may still turn off', s.keep_awake, (v) => (s.keep_awake = v))}
        {@render toggle('Notifications', 'When it finishes or needs you and the window is in the background. Short questions can be answered right there', s.notify, (v) => (s.notify = v))}
        {#if s.notify}<div class="opt sub"><span class="grow"><small>See one, to check that Windows lets them through</small></span><button class="btn small" onclick={() => app.do('try_notice')}>Show one</button></div>
        {@render toggle('Tell me when it goes in circles', 'When its score stands still for hours, or many commits finish nothing. Ghost is told first and decides what to do. You hear of it when that didn’t help', s.score_notice, (v) => (s.score_notice = v))}{/if}
        {#if app.two}
          <h2>Window</h2>
          <div class="opt"><span class="grow"><b>The new window</b><small>Written in Blood. It opens faster and needs less memory. Your sessions are the same in both. {#if working}Ghost restarts for this, so it has to be done with its work first{/if}</small></span><button class="btn small" disabled={working} onclick={() => app.do('switch_window', { to: 'blood' })}>Use the new one</button></div>
        {/if}
      {:else if app.section === 'rights'}
        <h2>Commands it may run without asking</h2>
        {#each rules as r}<div class="opt"><span class="grow"><span class="mono">{r.c}</span><small>{r.p === '*' ? 'everywhere' : base(r.p)}</small></span><button class="btn small quiet" onclick={() => dropRule(r.p, r.c)}>Remove</button></div>{:else}<p>None beyond what the chosen mode allows.</p>{/each}
        <h2>MCP tools it may use without asking</h2>
        {#each tools as r}<div class="opt"><span class="grow"><span class="mono">{r.t}</span><small>{r.p}</small></span><button class="btn small quiet" onclick={() => dropTool(r.p, r.t)}>Remove</button></div>{:else}<p>None, apart from tools whose server says they only read.</p>{/each}
      {:else if app.section === 'guides'}
        <div class="gh"><input class="field" placeholder="Find a guide" bind:value={find} spellcheck="false" /><span>{app.skills.length} guides</span></div>
        <p>The agent sees the names of these guides and loads one only when a task needs it. Type / and a name to use one yourself. Add your own in <span class="mono">.ghost\skills</span> in your user folder.</p>
        {#each groups as [g, list]}
          <h2>{g}</h2>
          {#each list as k}<div class="opt"><span class="grow"><b class="mono">{k.name}</b><small>{k.description}</small></span>{#if k.path}<button class="icon" aria-label="Show the file" title="Show the file" onclick={() => app.do('open_path', { path: k.path })}><Icon name="folder" size={14} /></button>{/if}</div>{/each}
        {:else}<p>No guide matches.</p>{/each}
      {:else if app.section === 'memory'}
        <p>Ghost's working notes, one per line. It adds, changes and removes them itself, and you can too. They're advice to itself, not rules: what you say in a chat always counts more.</p>
        <h2>About you</h2>
        {#if user !== null}<textarea class="field" rows="7" bind:value={user} onchange={() => app.do('save_memory', { project: null, text: user })} placeholder="Nothing saved yet"></textarea>{/if}
        {#if where}<h2>About {base(where)}</h2>
        {#if proj !== null}<textarea class="field" rows="7" bind:value={proj} onchange={() => app.do('save_memory', { project: where, text: proj })} placeholder="Nothing saved yet"></textarea>{/if}{/if}
      {:else if app.section === 'updates'}
        <div class="ver"><b>Ghost {app.version}</b>
          <small aria-live="polite" class:bad={!!u.error}>{#if u.doing === 'looking'}Asking GitHub…{:else if u.error}{u.error}{:else if u.found}{u.found.version} is out{:else if u.looked}This is the newest version{:else}Not checked yet{/if}</small>
          {#if u.found}<button class="btn main" onclick={() => (app.dialog = 'update')}>Update to {u.found.version}</button>{:else}<button class="btn" disabled={u.doing === 'looking'} onclick={() => app.do('update_look')}>Look now</button>{/if}</div>
        {@render toggle('Look for new versions', 'Asks Ghost’s page on GitHub when it starts and twice a day. Nothing is installed until you say so', s.updates, (v) => (s.updates = v))}
        <h2>More</h2>
        <div class="opt"><span class="grow"><b>What changed</b><small>Every version with its notes, on GitHub</small></span><button class="btn small" onclick={() => app.do('open_link', { url: 'https://github.com/Gh0st2222/ghost-harness/releases' })}>Open</button></div>
        <div class="opt"><span class="grow"><b>Report a problem</b><small>On GitHub, where others can find the answer too</small></span><button class="btn small" onclick={() => app.do('open_link', { url: 'https://github.com/Gh0st2222/ghost-harness/issues' })}>Open</button></div>
      {:else if app.section === 'storage'}
        <Storage />
        <h2>Cleaning up by itself</h2>
        {@render toggle('Tidy up after Rust builds', 'Clears the compiler’s notes that weren’t used for three days, in projects Ghost works in. They only speed up a build', s.tidy, (v) => (s.tidy = v))}
        <label class="opt"><span class="grow"><b>Keep undo for</b><small>Days after a session was last used. Pinned sessions keep it for good. Older undo data is deleted to save disk space</small></span><input class="field num" type="number" min="1" max="3650" bind:value={s.undo_days} onchange={save} /></label>
      {:else if app.section === 'copy'}
        <p>Ghost can keep a second copy of your projects with their Git history, your chats and its notes. If your drive breaks, you still have them. Choose a folder on another drive.</p>
        <h2>Where to</h2>
        {#if s.copy_to}
          <div class="opt"><span class="grow"><b class="mono">{s.copy_to}</b>
            <small aria-live="polite">{#if c.busy}Copying…{:else if c.at}Last copied {when(c.at)}{:else}Not copied yet{/if}</small></span>
            <button class="btn small" disabled={c.busy} onclick={() => app.do('copy_now')}>Copy now</button><button class="btn small" onclick={chooseCopy}>Change</button></div>
          {#if c.error}<p class="bad gap" role="alert">The last copy didn’t work: {c.error}</p>{/if}
          {#if c.same_disk.length && !c.error}<p class="warn gap">On the same disk as this folder: {c.same_disk.map((n) => n || 'your chats and notes').join(', ')}. If that disk breaks, both are gone.</p>{/if}
          <div class="opt sub"><span class="grow"><small>The folder has a note that explains how to get things back</small></span>{#if c.place && c.at}<button class="btn small quiet" onclick={() => app.do('open_path', { path: c.place })}>Show in Explorer</button>{/if}<button class="btn small quiet" onclick={() => setCopy('')}>Switch off</button></div>
        {:else}
          <div class="opt"><span class="grow"><b>No second copy</b><small>Off until you choose a folder</small></span><button class="btn small main" onclick={chooseCopy}>Choose a folder</button></div>
        {/if}
        <h2>What is copied</h2>
        <p>After each commit and at the end of each turn, only what is new. Passwords and keys saved in Ghost stay on this computer. Files that Git ignores, such as build output, are left out, and so is a session about a whole drive or your user folder. Switching it off leaves the copy where it is.</p>
      {:else if app.section === 'servers'}
        <p>MCP servers give the agent more tools. Paste the same JSON other apps use. Changes apply to new sessions.</p>
        <textarea class="field mono" rows="12" bind:value={mcp} spellcheck="false" placeholder={'{\n  "blender": { "command": "uvx", "args": ["blender-mcp"] }\n}'}></textarea>
        {#if mcpBad}<p class="bad">{mcpBad}</p>{/if}
        <button class="btn main" onclick={saveMcp}>Save and connect</button>
        <h2>Status</h2>
        {#each status ?? [] as x}<div class="opt"><span class="grow"><b>{x.name}</b><small class:bad={!x.ok}>{x.ok ? `Connected, ${x.tools} tool${x.tools === 1 ? "" : "s"}` : x.error}</small></span></div>{:else}<p>{status ? 'No servers yet.' : 'Connecting'}</p>{/each}
      {:else}
        <h2>Shortcuts</h2>
        {#each [['Send', 'Enter'], ['New line', 'Shift Enter'], ['Stop the agent', 'Esc Esc'], ['Stop every agent, from any app', 'Ctrl Alt Esc'], ['Switch between Plan, Ask and Auto', 'Shift Tab'], ['Go to a session or do something', 'Ctrl K'], ['New session', 'Ctrl N'], ['Sessions', 'Ctrl B'], ['Side pane', 'Ctrl J'], ['Larger or smaller text', 'Ctrl + / −'], ['Settings', 'Ctrl ,'], ['Mention a file', '@'], ['Commands and guides', '/'], ['Earlier messages', '↑']] as [n, k]}<div class="opt"><span class="grow">{n}</span>{#each k.split(' ') as x}<kbd>{x}</kbd>{/each}</div>{/each}
      {/if}
    </main>
  </div>
</div>

<style>
  .veil { position: fixed; inset: 0; z-index: 60; display: grid; place-items: center; background: rgb(0 0 0 / 0.5); padding: 24px; }
  .card { position: relative; z-index: 0; width: min(860px, 100%); height: min(660px, 100%); display: flex; padding: 0; overflow: hidden; border-radius: 13px; }
  nav { width: 200px; flex: none; padding: 17px 10px 12px; border-right: 1px solid var(--line); display: flex; flex-direction: column; gap: 1px; overflow-y: auto; }
  h1 { font-size: 1.14em; font-weight: 650; margin: 0 9px 12px; }
  nav .row { color: var(--soft); } nav .row.on { color: var(--text); font-weight: 600; }
  nav small { padding: 0 9px; color: var(--faint); font-size: 0.9em; } nav div + div { margin-top: 9px; padding-top: 9px; border-top: 1px solid var(--line); } .new { width: 8px; height: 8px; border-radius: 50%; background: var(--light); flex: none; }
  main { flex: 1; min-width: 0; overflow-y: auto; padding: 14px 26px 32px; user-select: text; }
  .close { position: absolute; right: 9px; top: 9px; z-index: 2; }
  main :global(h2) { font: 600 0.93em/1.4 var(--sans); color: var(--faint); margin: 28px 0 4px; }
  main > :global(h2:first-child) { margin-top: 6px; }
  main > :global(p:first-child) { margin: 4px 44px 14px 0; }
  main :global(.opt) { display: flex; align-items: center; gap: 14px; width: 100%; padding: 9px 0; border-bottom: 1px solid var(--line); }
  main :global(.opt:last-child) { border-bottom: 0; }
  main :global(.opt b) { font-weight: 550; display: block; }
  main :global(small) { display: block; color: var(--faint); font-size: 0.93em; line-height: 1.42; overflow-wrap: anywhere; }
  main :global(p) { color: var(--soft); margin: 0 0 14px; }
  .bad { color: var(--danger); } .warn { color: var(--warn); } .gap { margin: 10px 0; overflow-wrap: anywhere; } .mono { overflow-wrap: anywhere; }
  .seg { display: flex; border: 1px solid var(--line-strong); border-radius: 7px; overflow: hidden; flex: none; }
  .seg button { height: 30px; padding: 0 11px; color: var(--soft); } .seg button + button { border-left: 1px solid var(--line); }
  .seg .on { background: var(--press); color: var(--text); font-weight: 550; }
  .spent { display: flex; gap: 40px; padding: 4px 0 8px; font-variant-numeric: tabular-nums; } .spent b { display: block; font-size: 1.35em; font-weight: 600; } .tiny { color: var(--faint); font-size: 0.93em; }
  .num { width: 112px; flex: none; }
  .ver { display: grid; grid-template-columns: 1fr auto; align-items: center; gap: 0 14px; padding: 8px 44px 16px 0; border-bottom: 1px solid var(--line); } .ver b { font-size: 1.28em; font-weight: 650; } .ver small { grid-row: 2; } .ver .btn { grid-row: 1 / 3; grid-column: 2; }
  main > :global(.drive:first-child) { margin: 6px 44px 14px 0; }
  .themes { display: grid; grid-template-columns: repeat(auto-fit, minmax(120px, 1fr)); gap: 14px; padding: 6px 0; }
  .themes button { display: grid; gap: 7px; color: var(--soft); } .themes .on { color: var(--text); font-weight: 600; }
  .pv { height: 92px; border-radius: 9px; border: 1px solid var(--line-strong); padding: 13px; display: grid; gap: 7px; align-content: start; }
  .on .pv { outline: 2px solid var(--text); outline-offset: 2px; }
  .pv i { height: 7px; border-radius: 4px; width: 72%; } .pv i + i { width: 48%; opacity: 0.5; } .pv em { width: 9px; height: 14px; border-radius: 2px; }
  .graphite { background: #161616; } .graphite i { background: #ebeae7; } .pv em { background: #96eccd; }
  .blood { background: #0a0a0a; } .blood i { background: #f2f0f0; } .blood em { background: #ed2b48; }
  .paper { background: #fcfcfb; } .paper i { background: #1d1d1b; } .paper em { background: #1b9a74; }
  .glass { background: linear-gradient(130deg, #4a5f63, #23282f 55%, #5b5262); } .glass i { background: #f4f4f2; }
  .gh { display: flex; align-items: center; gap: 14px; margin: 24px 0 12px; color: var(--faint); white-space: nowrap; }
  textarea { user-select: text; } .btn.main { margin-top: 10px; }
  .procard { border: 1px solid var(--line-strong); border-radius: var(--radius); padding: 12px 14px; margin: 12px 0 4px; display: flex; flex-direction: column; gap: 8px; }
  .procard .phead { display: flex; align-items: center; gap: 10px; flex-wrap: wrap; } .procard .who { color: var(--soft); }
  .pbars { display: grid; grid-template-columns: repeat(3, 1fr); gap: 12px; } .pbar small { display: block; color: var(--faint); font-size: 0.9em; }
  .ptrack { height: 5px; border-radius: 3px; background: var(--line); overflow: hidden; margin: 3px 0; } .pfill { display: block; height: 100%; background: var(--add, #2fd07a); border-radius: 3px; } .phot { background: var(--danger); }
  @media (max-width: 560px) { .pbars { grid-template-columns: 1fr; } }
  @media (max-width: 720px) { .card { flex-direction: column; } nav { width: auto; flex-direction: row; flex-wrap: wrap; border: 0; border-bottom: 1px solid var(--line); padding: 10px 44px 8px 10px; max-height: 120px; } nav h1, nav small, nav > .grow { display: none; } nav div { display: contents; } nav .row .grow { flex: none; } nav .row { width: auto; } main :global(.opt) { flex-wrap: wrap; } }
</style>
