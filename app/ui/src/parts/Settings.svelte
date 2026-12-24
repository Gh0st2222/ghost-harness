<script lang="ts">
  import { app, base, effortNames, modes, money, tokens, home } from '../lib/store.svelte';
  import Connect from './Connect.svelte';
  import Icon from './Icon.svelte';
  const s = $derived(app.settings);
  const parts = [
    ['account', 'Account'], ['agent', 'Agent'], ['look', 'Appearance'], ['rights', 'Permissions'], ['guides', 'Guides'], ['memory', 'Memory'], ['servers', 'MCP servers'], ['keys', 'Shortcuts'],
  ];
  const save = () => app.save();
  let find = $state('');
  let user = $state<string | null>(null);
  let proj = $state<string | null>(null);
  const where = $derived(app.meta ? home(app.meta) : app.project);
  let mcp = $state(JSON.stringify(app.settings.mcp, null, 2));
  let spent = $state<number[] | null>(null);
  let mcpBad = $state('');
  let status = $state<any[] | null>(null);
  $effect(() => {
    if (app.section === 'memory' && user === null) {
      app.do<string>('memory', { project: null }).then((t) => (user = t ?? ''));
      if (where) app.do<string>('memory', { project: where }).then((t) => (proj = t ?? ''));
    }
    if (app.section === 'account' && !spent) app.do<number[]>('spent').then((x) => (spent = x ?? null));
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
      {#each parts as [id, name]}<button class="row" class:on={app.section === id} onclick={() => (app.section = id)}>{name}</button>{/each}
      <span class="grow"></span><small>Ghost {app.version}</small>
    </nav>
    <button class="icon close" use:grab aria-label="Close settings" onclick={() => (app.dialog = null)}><Icon name="close" /></button>
    <main>
      {#if app.section === 'account'}
        <h2>Connection</h2>
        <Connect />
        {#if spent}<h2>Spent, by Ghost's own count</h2>
        <div class="spent">{#each ['Today', 'Last 7 days', 'This month'] as name, i}<div><b>{money(spent[i])}</b><small>{name}</small></div>{/each}</div>
        <p class="tiny">Without deleted sessions and other apps. The OpenCode Console has the exact figures.</p>{/if}
        <h2>Model for new sessions</h2>
        <div class="list">
          {#each app.models.filter((m) => m.featured || m.id === s.model).slice(0, 12) as m}
            <button class="opt" role="radio" aria-checked={s.model === m.id} onclick={() => ((s.model = m.id), save(), app.meta && app.change({ model: m.id }))}>
              <span class="grow"><b>{m.name}</b><small>{tokens(m.context)} context{m.vision ? ', sees pictures' : ', no pictures, so no computer control'}, ${m.price_in} in and ${m.price_out} out per million{m.factor > 1 ? `, ${m.factor} times that right now` : ''}</small></span>
              {#if s.model === m.id}<Icon name="check" />{/if}
            </button>
          {:else}<p>The model list couldn't be loaded. DeepSeek V4.1 Flash is used.</p>{/each}
        </div>
      {:else if app.section === 'agent'}
        <h2>New sessions start with</h2>
        <div class="opt"><span class="grow"><b>Freedom</b><small>{modes.find((m) => m.id === s.mode)!.about}</small></span>{@render seg(modes.map((m) => [m.id, m.name === 'Full access' ? 'Full' : m.name]), s.mode, (v) => (s.mode = v as any))}</div>
        <div class="opt"><span class="grow"><b>Thinking</b><small>How long it thinks before acting</small></span>{@render seg(Object.entries(effortNames), s.effort, (v) => (s.effort = v))}</div>
        <h2>While it works</h2>
        {@render toggle('Last check', 'Before it finishes work it hasn’t tested, Ghost shows the model your request again and asks it to check', s.final_check, (v) => (s.final_check = v))}
        {@render toggle('Look for errors after edits', 'Tells the model right away when an edit breaks the code. TypeScript is also checked for type errors, with the compiler of the project', s.code_check, (v) => (s.code_check = v))}
        {@render toggle('Web search', 'Free. Ghost asks several sources, such as DuckDuckGo, Stack Overflow and Microsoft Learn, and reads the best pages', s.web_search, (v) => (s.web_search = v))}
        {#if s.web_search && (s.provider === 'go' || s.provider === 'zen')}{@render toggle('Paid search as a reserve', 'When DuckDuckGo pauses Ghost or finds nothing, it also asks OpenCode’s search, at $0.01 each. Has to be switched on in the OpenCode Console too', s.paid_search, (v) => (s.paid_search = v))}{/if}
        {@render toggle('Keep the computer awake', 'Windows doesn’t go to sleep while Ghost works. The screen may still turn off', s.keep_awake, (v) => (s.keep_awake = v))}
        {@render toggle('Notifications', 'When it finishes or needs you and the window is in the background', s.notify, (v) => (s.notify = v))}
        <label class="opt"><span class="grow"><b>Condense at</b><small>Conversation length at which old messages become notes, in tokens. Smaller costs less, larger remembers more detail</small></span><input class="field num" type="number" min="40000" max="800000" step="10000" bind:value={s.compact_at} onchange={save} /></label>
        <label class="opt"><span class="grow"><b>Command time limit</b><small>Seconds, unless the agent sets its own</small></span><input class="field num" type="number" min="10" max="1800" step="10" bind:value={s.shell_timeout} onchange={save} /></label>
        <label class="opt"><span class="grow"><b>Keep undo for</b><small>Days after a session was last used. Pinned sessions keep it for good. Older undo data is deleted to save disk space</small></span><input class="field num" type="number" min="1" max="3650" bind:value={s.undo_days} onchange={save} /></label>
      {:else if app.section === 'look'}
        <h2>Theme</h2>
        <div class="themes">
          {#each [['graphite', 'Graphite'], ['paper', 'Paper'], ['glass', 'Glass']] as [id, name]}
            <button class:on={s.theme === id} aria-pressed={s.theme === id} onclick={() => ((s.theme = id), save())}><span class="pv {id}"><i></i><i></i><em></em></span>{name}</button>
          {/each}
        </div>
        <h2>Text</h2>
        <div class="opt"><span class="grow"><b>Size</b></span>{@render seg([['13', 'Small'], ['14', 'Normal'], ['15', 'Large'], ['17', 'Larger']], String(s.text_size), (v) => (s.text_size = +v))}</div>
      {:else if app.section === 'rights'}
        <h2>Computer control</h2>
        {@render toggle('Lend the real mouse without asking', 'For the few apps that ignore background input. Ghost waits until you pause, acts for a moment and puts your pointer back', s.real_input, (v) => (s.real_input = v))}
        <h2>Apps it may use without asking</h2>
        {#each s.allowed_apps as a}<div class="opt"><span class="grow mono">{a}</span><button class="btn small quiet" onclick={() => ((s.allowed_apps = s.allowed_apps.filter((x) => x !== a)), save())}>Remove</button></div>{:else}<p>None. Ghost asks the first time it wants to use an app. Password managers and Windows security screens are always off limits.</p>{/each}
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
        <p>Notes the agent keeps between sessions. New sessions read them, so correct or delete anything that's wrong.</p>
        <h2>About you</h2>
        {#if user !== null}<textarea class="field" rows="7" bind:value={user} onchange={() => app.do('save_memory', { project: null, text: user })} placeholder="Nothing saved yet"></textarea>{/if}
        {#if where}<h2>About {base(where)}</h2>
        {#if proj !== null}<textarea class="field" rows="7" bind:value={proj} onchange={() => app.do('save_memory', { project: where, text: proj })} placeholder="Nothing saved yet"></textarea>{/if}{/if}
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
  nav { width: 188px; flex: none; padding: 17px 10px 12px; border-right: 1px solid var(--line); display: flex; flex-direction: column; gap: 1px; overflow-y: auto; }
  h1 { font-size: 1.14em; font-weight: 650; margin: 0 9px 12px; }
  nav .row { color: var(--soft); } nav .row.on { color: var(--text); font-weight: 600; }
  nav small { padding: 0 9px; }
  main { flex: 1; min-width: 0; overflow-y: auto; padding: 17px 24px 32px; user-select: text; }
  .close { position: absolute; right: 9px; top: 9px; z-index: 2; }
  h2 { font: 400 0.86em var(--mono); color: var(--faint); margin: 26px -24px 8px; padding: 6px 24px; background: var(--bg); border-block: 1px solid var(--line); }
  :global([data-theme='glass']) h2 { background: rgb(0 0 0 / 0.2); }
  main > h2:first-child { margin-top: 28px; }
  main > p:first-child { margin-top: 28px; }
  .opt { display: flex; align-items: center; gap: 14px; width: 100%; padding: 9px 0; border-bottom: 1px solid var(--line); }
  .opt:last-child { border-bottom: 0; }
  .opt b { font-weight: 550; display: block; }
  small { display: block; color: var(--faint); font-size: 0.93em; line-height: 1.42; overflow-wrap: anywhere; }
  p { color: var(--soft); margin: 0 0 14px; }
  .bad { color: var(--danger); }
  .sw { width: 36px; height: 20px; border: 1.5px solid var(--faint); border-radius: 11px; position: relative; flex: none; transition: border-color 0.15s; }
  .sw::after { content: ''; position: absolute; width: 11px; height: 11px; left: 3px; top: 3px; border-radius: 50%; background: var(--faint); transition: transform 0.15s, background 0.15s; }
  .sw.on { border-color: var(--text); } .sw.on::after { transform: translateX(16px); background: var(--text); }
  .seg { display: flex; border: 1px solid var(--line-strong); border-radius: 7px; overflow: hidden; flex: none; }
  .seg button { height: 30px; padding: 0 11px; color: var(--soft); } .seg button + button { border-left: 1px solid var(--line); }
  .seg .on { background: var(--press); color: var(--text); font-weight: 550; }
  .spent { display: flex; gap: 40px; padding: 4px 0 8px; font-variant-numeric: tabular-nums; } .spent b { display: block; font-size: 1.35em; font-weight: 600; } .tiny { color: var(--faint); font-size: 0.93em; }
  .num { width: 112px; flex: none; }
  .themes { display: grid; grid-template-columns: repeat(3, 1fr); gap: 14px; padding: 6px 0; }
  .themes button { display: grid; gap: 7px; color: var(--soft); } .themes .on { color: var(--text); font-weight: 600; }
  .pv { height: 92px; border-radius: 9px; border: 1px solid var(--line-strong); padding: 13px; display: grid; gap: 7px; align-content: start; }
  .on .pv { outline: 2px solid var(--text); outline-offset: 2px; }
  .pv i { height: 7px; border-radius: 4px; width: 72%; } .pv i + i { width: 48%; opacity: 0.5; } .pv em { width: 9px; height: 14px; border-radius: 2px; }
  .graphite { background: #161616; } .graphite i { background: #ebeae7; } .pv em { background: #96eccd; }
  .paper { background: #fcfcfb; } .paper i { background: #1d1d1b; } .paper em { background: #1b9a74; }
  .glass { background: linear-gradient(130deg, #4a5f63, #23282f 55%, #5b5262); } .glass i { background: #f4f4f2; }
  .gh { display: flex; align-items: center; gap: 14px; margin: 24px 0 12px; color: var(--faint); white-space: nowrap; }
  textarea { user-select: text; } .btn.main { margin-top: 10px; }
  @media (max-width: 720px) { .card { flex-direction: column; } nav { width: auto; flex-direction: row; flex-wrap: wrap; border: 0; border-bottom: 1px solid var(--line); padding: 10px 44px 8px 10px; max-height: 120px; } nav h1, nav small, nav .grow { display: none; } nav .row { width: auto; } .opt { flex-wrap: wrap; } }
</style>
