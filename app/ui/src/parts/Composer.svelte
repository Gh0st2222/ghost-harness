<script lang="ts">
  import { getCurrentWebview } from '@tauri-apps/api/webview';
  import { onDestroy, onMount, tick, untrack } from 'svelte';
  import { app, dollars, effortNames, many, modes, money, nearest, tokens, ESC_HINT } from '../lib/store.svelte';
  import type { Mode, Shot } from '../lib/types';
  import Icon from './Icon.svelte';
  import Menu from './Menu.svelte';
  import ModelPick from './ModelPick.svelte';
  let { home = false }: { home?: boolean } = $props();
  let area: HTMLTextAreaElement;
  let where = app.meta?.id ?? '';
  let text = $state(app.drafts.get(where)?.text ?? '');
  let images = $state<Shot[]>(app.drafts.get(where)?.images ?? []);
  // What wasn't sent stays with its session.
  $effect.pre(() => {
    const id = app.meta?.id ?? '';
    untrack(() => {
      if (id === where) return;
      app.keepDraft(where, text, images);
      where = id;
      ({ text, images } = app.drafts.get(id) ?? { text: '', images: [] });
    });
  });
  $effect(() => {
    void [text, images.length];
    const t = setTimeout(() => app.keepDraft(where, text, images), 400);
    return () => clearTimeout(t);
  });
  let gone = false;
  onDestroy(() => ((gone = true), app.keepDraft(where, text, images)));
  let over = $state(false);
  let sending = $state(false);
  let menu = $state<{ kind: 'file' | 'slash'; from: number; items: { name: string; about: string; put?: string; run?: () => void }[]; at: number } | null>(null);
  let newMode = $state<Mode>(app.settings.mode);
  let newEffort = $state(app.settings.effort);
  let picked = $state('');
  const newModel = $derived(picked || app.settings.model);
  /** Chosen on the start page, before there is a session. */
  let newAway = $state<{ limit: number; goal: string } | null>(null);
  let width = $state(0);
  const away = $derived(app.meta ? app.meta.away : newAway && { since: 0, ...newAway, start: 0, rounds: 0, rest: 0, need: '' });
  /** What has to be reached before it may stop. */
  let goal = $state('');
  function sleep(limit: number | null) {
    const next = limit === null ? null : { limit, goal: goal.trim().replace(/^until\s+/i, '') };
    if (app.meta) app.sleep(next);
    else newAway = next;
    goal = '';
    tick().then(() => area?.focus());
  }
  /** The amount typed into the menu. The last one is offered again. */
  let amount = $state(localStorage.amount ?? '');
  const typed = $derived(/^\s*\$?\s*\d+([.,]\d{1,2})?\s*$/.test(amount) ? +amount.replace(/[$\s]/g, '').replace(',', '.') : 0);
  const night = $derived.by(() => {
    if (!away) return '';
    const cost = app.meta ? money(Math.max(0, app.meta.total.cost - away.start)) : '';
    const parts = [
      away.rest ? `waits until ${new Date(away.rest).toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })}` : '',
      away.rounds ? `sent on ${away.rounds === 1 ? 'once' : `${away.rounds} times`}` : '',
      cost ? (away.limit ? `${cost} of ${dollars(away.limit)}` : cost) : away.limit ? `up to ${dollars(away.limit)}` : '',
    ];
    return parts.filter(Boolean).join(', ');
  });
  const live = $derived(app.now);
  const mode = $derived(app.meta?.mode ?? newMode);
  const model = $derived(app.model(app.meta?.model ?? newModel));
  const effort = $derived(nearest(model?.efforts ?? [], app.meta?.effort ?? newEffort));
  const limit = $derived(Math.min(app.settings.compact_at, (model?.context ?? 1e6) * 0.8));
  const full = $derived(Math.min(1, (app.meta?.context ?? 0) / limit));

  $effect(() => {
    if (app.draft) untrack(() => {
      if (!app.draft) return;
      text = [text.trim(), app.draft.text].filter(Boolean).join('\n\n');
      images = [...images, ...(app.draft.images ?? [])];
      app.draft = null;
      tick().then(() => (area.focus(), area.setSelectionRange(text.length, text.length)));
    });
  });
  $effect(() => {
    // Back to writing after a session opens, a dialog closes or a question is answered.
    void [app.meta?.id, live.asks.length];
    if (!app.dialog && !live.asks.length) area?.focus();
  });
  $effect(() => {
    text;
    if (!area) return;
    area.style.height = '0';
    area.style.height = Math.min(area.scrollHeight, 320) + 'px';
  });

  onMount(() => {
    const off = getCurrentWebview().onDragDropEvent(async ({ payload: p }) => {
      if (p.type === 'enter') over = true;
      if (p.type === 'leave') over = false;
      if (p.type !== 'drop') return;
      over = false;
      await add(p.paths);
      area.focus();
    });
    return () => void off.then((f) => f());
  });

  /** Pictures are shown to the model, everything else is named so it can open it. */
  async function add(paths: string[]) {
    for (const path of paths) {
      if (/\.(png|jpe?g|gif|webp|bmp)$/i.test(path)) {
        const src = await app.do<string>('load_image', { path });
        if (src) images.push({ src, path });
      } else insert((path.includes(' ') ? `"${path}"` : path) + ' ');
    }
  }

  function insert(s: string, from = area.selectionStart) {
    text = text.slice(0, from) + s + text.slice(area.selectionEnd);
    tick().then(() => (area.focus(), area.setSelectionRange(from + s.length, from + s.length)));
  }

  const prompts = [
    { name: 'init', about: 'Write an AGENTS.md that explains this project to the agent', put: 'Look through this project and write an AGENTS.md for it: what it is, how to build, run and test it, where things are, and the conventions the code follows. Try each command before you write it down. If there already is an AGENTS.md, correct and improve that one. Keep it short. ' },
    { name: 'review', about: 'Look for mistakes in your uncommitted changes', put: 'Review the uncommitted changes in this project. Look for real bugs and risks first, name the file and line, and say how sure you are. Don’t change anything yet. ' },
  ];
  let turn = 0;
  async function look() {
    const me = ++turn;
    const at = area.selectionStart;
    const before = text.slice(0, at);
    const slash = before.match(/^\/([\w-]*)$/);
    const file = before.match(/(?:^|\s)@([^\s@]*)$/);
    if (slash) {
      const q = slash[1].toLowerCase();
      const own = [
        { name: 'compact', about: 'Condense the conversation to free up room', run: () => app.meta && app.do('compact', { id: app.meta.id }) },
        { name: 'undo', about: 'Go back to before your last message', run: async () => { const u = await app.lastSaid(); if (u && !app.now.running) app.back = u; } },
        { name: 'time', about: 'Show where the time went', run: () => (app.hours = true) },
      ].filter(() => !!app.meta);
      const known = new Set(app.commands.map((c) => c.name));
      const items: { name: string; about: string; put?: string; run?: () => void }[] = [
        ...own.map((c) => ({ ...c })),
        ...prompts.filter((c) => !known.has(c.name)),
        ...app.commands.map((c) => ({ name: c.name, about: c.description, put: c.body })),
        ...app.skills.map((s) => ({ name: s.name, about: s.description, put: `Use the ${s.name} guide. ` })),
      ].filter((c) => c.name.includes(q));
      items.sort((a, b) => +b.name.startsWith(q) - +a.name.startsWith(q));
      menu = items.length ? { kind: 'slash', from: 0, items: items.slice(0, 40), at: 0 } : null;
    } else if (file && (app.meta?.project ?? app.project)) {
      const list = (await app.do<string[]>('files', { project: app.meta?.project ?? app.project, query: file[1] })) ?? [];
      if (me !== turn) return;
      menu = list.length ? { kind: 'file', from: at - file[1].length, items: list.map((f) => ({ name: f, about: '', put: f + ' ' })), at: 0 } : null;
    } else menu = null;
  }
  function choose(i: number) {
    const m = menu!.items[i];
    const from = menu!.from;
    menu = null;
    if (m.run) {
      text = '';
      m.run();
    } else insert(m.put!, from);
  }

  async function send() {
    const t = text.trim();
    if ((!t && !images.length) || sending) return;
    if (!app.hasKey) return ((app.section = 'account'), void (app.dialog = 'settings'));
    if (!app.meta && !app.project) return app.say('Choose a folder to work in first.', true);
    sending = true;
    const keep = { text, images };
    const pics = images.map((p) => ({ data: p.src.slice(p.src.indexOf(',') + 1), path: p.path }));
    text = '';
    images = [];
    app.keepDraft(where, '', []);
    if (!(await app.send(t || 'Look at this.', pics, { mode: newMode, effort: newEffort, model: newModel }, app.meta ? null : newAway))) {
      // The start page may have given way to the new session by now.
      if (gone) app.draft = keep;
      else ({ text, images } = keep);
    }
    sending = false;
  }

  let lastEsc = 0;
  let recall = -1;
  function keys(e: KeyboardEvent) {
    if (e.isComposing) return;
    if (menu) {
      const n = menu.items.length;
      if (e.key === 'ArrowDown') menu.at = (menu.at + 1) % n;
      else if (e.key === 'ArrowUp') menu.at = (menu.at + n - 1) % n;
      else if (e.key === 'Enter' || (e.key === 'Tab' && !e.shiftKey)) choose(menu.at);
      else if (e.key === 'Escape') menu = null;
      else return;
      e.preventDefault();
      e.stopPropagation();
      tick().then(() => document.querySelector('.pop .on')?.scrollIntoView({ block: 'nearest' }));
      return;
    }
    if (e.key === 'Enter' && !e.shiftKey) {
      e.preventDefault();
      send();
    } else if (e.key === 'Escape' && live.running) {
      if (Date.now() - lastEsc < 900) app.do('stop', { id: app.meta!.id });
      else app.say(ESC_HINT);
      lastEsc = Date.now();
    } else if (e.key === 'ArrowUp' && (!text || recall >= 0) && (app.entries.length || app.early.count)) {
      const mine = [...app.early.said.map((s) => s[1]), ...app.entries.filter((x) => x.type === 'user' && !x.auto).map((x) => (x as any).text as string)].reverse();
      if (recall + 1 < mine.length) ((text = mine[++recall]), e.preventDefault());
    } else if (e.key.length === 1) recall = -1;
  }
  async function paste(e: ClipboardEvent) {
    for (const f of e.clipboardData?.files ?? []) {
      if (!f.type.startsWith('image/')) continue;
      e.preventDefault();
      const r = new FileReader();
      r.onload = () => images.push({ src: r.result as string });
      r.readAsDataURL(f);
    }
  }
  async function attach() {
    const { open } = await import('@tauri-apps/plugin-dialog');
    const got = await open({ multiple: true, title: 'Add pictures or files' });
    await add(got ?? []);
  }
</script>

{#if live.queue.length && live.running}
  <div class="queue">
    {#each live.queue as q, i}
      <div>
        <span class="cut grow">{q.text}{#if q.pictures}<small> with {many(q.pictures, 'picture')}</small>{/if}</span>
        {#if !i}<small title="It finishes its thought first, and a long command goes on in the background">It reads this before its next step</small>{/if}
        <button class="icon" aria-label="Take back and edit" title="Take back and edit" onclick={() => app.takeBack(i)}><Icon name="pencil" size={13} /></button>
        <button class="icon" aria-label="Discard this message" title="Discard" onclick={() => app.do('take_back', { id: app.meta!.id, at: i })}><Icon name="close" size={13} /></button>
      </div>
    {/each}
  </div>
{/if}
{#if away}
  <div class="night" role="status">
    <Icon name="moon" size={14} />
    <span class="grow cut" title={away.need || away.goal || undefined}>{#if away.need}Ghost needs you: {away.need}{:else}Ghost keeps working until {away.goal || 'everything is finished'}{/if}</span>{#if night}<small>{night}</small>{/if}
    <button class="btn small" title="Ghost finishes what it is doing and then stops as usual" onclick={() => sleep(null)}>{app.meta ? 'I’m back' : 'Turn off'}</button>
  </div>
{/if}
{#if live.winding}
  <div class="night" role="status">
    <Icon name="flag" size={14} />
    <span class="grow cut">Ghost brings this to a safe point{app.update.doing === 'waiting' ? ', updates itself and then carries on' : ' and then stops'}</span>
    <button class="btn small" onclick={() => (app.update.doing === 'waiting' ? app.do('update_cancel') : app.do('wind_down', { id: app.meta!.id, on: false }))}>{app.update.doing === 'waiting' ? 'Not now' : 'Keep going'}</button>
  </div>
{/if}
<div class="box" class:over class:home bind:clientWidth={width}>
  {#if menu}
    <div class="pop float" role="listbox">
      {#each menu.items as m, i}
        <button class="row" class:on={i === menu.at} role="option" aria-selected={i === menu.at} onmousedown={(e) => (e.preventDefault(), choose(i))}>
          <span class="mono nm cut">{menu.kind === 'slash' ? '/' : ''}{m.name}</span>{#if m.about}<span class="cut about">{m.about}</span>{/if}
        </button>
      {/each}
    </div>
  {/if}
  {#if images.length}
    <div class="pics">{#each images as s, i}<div><button class="see" aria-label="Enlarge picture" onclick={() => (app.zoom = s)}><img src={s.src} alt="" /></button><button class="off" aria-label="Remove picture" onclick={() => images.splice(i, 1)}><Icon name="close" size={11} /></button></div>{/each}</div>
    {#if model && !model.vision}<p class="blind">{model.name} can’t see pictures. It only gets their file names. Choose another model below to have it look.</p>{/if}
  {/if}
  <textarea id="prompt" bind:this={area} bind:value={text} rows="1" spellcheck="false" placeholder={live.running ? 'Add something while it works' : home ? 'What should Ghost do?' : 'Reply, or type / for commands and @ for files'} oninput={look} onkeydown={keys} onpaste={paste} onblur={() => (menu = null)}></textarea>
  <div class="bar">
    <button class="icon" aria-label="Add pictures or files" title="Add pictures or files" onclick={attach}><Icon name="plus" /></button>
    <Menu up cls="pick {mode === 'full' ? 'full' : ''}" label="What Ghost may do alone (Shift+Tab)" items={modes.map((m) => ({ name: m.name, about: m.about, on: m.id === mode, pick: () => (app.meta ? app.change({ mode: m.id }) : (newMode = m.id)) }))}>{modes.find((m) => m.id === mode)!.name}<Icon name="down" size={12} /></Menu>
    {#if !model || model.efforts.length > 1}
      <Menu up cls="pick" label="How long it thinks" items={(model?.efforts ?? ['low', 'high', 'max']).map((x) => ({ name: effortNames[x] ?? x, about: { minimal: 'Hardly thinks at all', low: 'Fast, for simple requests', medium: 'For everyday requests', high: 'The normal choice', xhigh: 'For long and difficult work', max: 'Slower and costs more, for hard problems' }[x], on: x === effort, pick: () => (app.meta ? app.change({ effort: x }) : (newEffort = x)) }))}>{effortNames[effort] ?? effort}<Icon name="down" size={12} /></Menu>
    {/if}
    {#if app.models.length > 1}<ModelPick up value={app.meta?.model ?? newModel} pick={(m) => (app.meta ? app.change({ model: m }) : (picked = m))} />{/if}
    {#if !away}
      <Menu up cls="pick" label="I’m sleeping: Ghost keeps working until everything is finished" items={[1, 3, 10, 0].map((n) => ({ name: n ? `Spend up to $${n}` : 'No spending limit', about: n ? undefined : 'It still stops when it gets nowhere', pick: () => void sleep(n) }))}><Icon name="moon" size={14} />{#if width > 560}<span class="sleep">I’m sleeping</span>{/if}
        {#snippet top()}
          <div class="goal"><label for="goal">Keep going until</label>
            <input id="goal" class="field" data-first bind:value={goal} maxlength="1000" placeholder="everything is finished" autocomplete="off" spellcheck="false"
              onkeydown={(e) => { if (e.key === 'Enter') (e.preventDefault(), e.currentTarget.closest('.menu')?.querySelector<HTMLElement>('.row')?.focus()); }} /></div>
          {#if model && !model.priced}<p class="free">Ghost doesn’t know what this model costs, so a limit has no effect.</p>{/if}
        {/snippet}
        {#snippet own(close: () => void)}
          <form class="own" onsubmit={(e) => { e.preventDefault(); if (typed) ((localStorage.amount = amount.trim()), close(), sleep(typed)); }}>
            <label for="amount">Your own limit</label>
            <span class="sum">$<input id="amount" bind:value={amount} inputmode="decimal" maxlength="8" placeholder="5.00" autocomplete="off" /></span>
            <button class="btn small" disabled={!typed}>Start</button>
          </form>
        {/snippet}
      </Menu>
    {/if}
    <span class="grow"></span>
    {#if app.meta && app.meta.context > 0}
      <span class="use" title={`${tokens(app.meta.context)} tokens in this conversation. It is condensed at ${tokens(limit)}.${app.meta.total.cost > 0 ? `\nThis session cost about ${money(app.meta.total.cost)}.` : ''}${(model?.factor ?? 1) > 1 ? `\nBusy hours: prices are ${model!.factor} times higher right now.` : ''}`}>
        <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><circle cx="8" cy="8" r="6" /><circle class="f" cx="8" cy="8" r="6" pathLength="100" stroke-dasharray="{Math.max(2, full * 100)} 100" /></svg>
        {app.meta.total.cost > 0 ? money(app.meta.total.cost) : `${Math.round(full * 100)}%`}
      </span>
    {/if}
    {#if live.running && !live.winding}
      <button class="pick" aria-label="Stop when safe" title="Ghost finishes the piece it is on, leaves it working and then stops" onclick={() => app.do('wind_down', { id: app.meta!.id, on: true })}><Icon name="flag" size={14} />{#if width > 640}<span class="sleep">Stop when safe</span>{/if}</button>
    {/if}
    {#if live.running && !text.trim()}
      <button class="go" aria-label="Stop" title="Stop (Esc twice, or Ctrl+Alt+Esc from anywhere)" onclick={() => app.do('stop', { id: app.meta!.id })}><Icon name="stop" /></button>
    {:else}
      <button class="go" aria-label="Send" title={live.running ? 'Send. It finishes its thought, then reads this (Enter)' : 'Send (Enter)'} disabled={(!text.trim() && !images.length) || sending} onclick={() => send()}><Icon name="up" /></button>
    {/if}
  </div>
</div>

<style>
  .box { position: relative; border: 1px solid var(--line-strong); border-radius: 13px; background: var(--raise); padding: 11px 9px 8px 14px; transition: border-color 0.12s; }
  .box:focus-within { border-color: var(--faint); }
  .box.over { border-color: var(--light); }
  textarea { display: block; width: 100%; background: none; border: 0; padding: 0 5px 0 0; resize: none; min-height: 24px; line-height: 1.55; font-size: 1.04em; user-select: text; }
  .home textarea { min-height: 66px; }
  .bar { display: flex; align-items: center; gap: 2px; margin: 8px 0 0 -7px; }
  .bar :global(.pick) { display: inline-flex; align-items: center; gap: 5px; height: 30px; padding: 0 8px; border-radius: 7px; color: var(--soft); }
  .bar :global(.pick:hover), .bar :global(.pick.open) { background: var(--hover); color: var(--text); }
  .bar :global(.pick.full) { color: var(--warn); }
  .bar :global(.model) { min-width: 0; max-width: 190px; } @media (max-width: 640px) { .bar :global(.model) { display: none; } }
  .bar .sleep { white-space: nowrap; }
  .goal { padding: 6px 7px 8px; margin-bottom: 4px; border-bottom: 1px solid var(--line); } .goal label { display: block; margin: 0 2px 5px; } .goal input { width: 100%; }
  .own { display: flex; align-items: center; gap: 9px; margin-top: 5px; padding: 8px 4px 4px 9px; border-top: 1px solid var(--line); } .own label { white-space: nowrap; }
  .sum { display: flex; align-items: center; gap: 4px; flex: 1; height: 27px; padding: 0 8px; border: 1px solid var(--line-strong); border-radius: 7px; color: var(--faint); } .sum:focus-within { border-color: var(--faint); }
  .sum input { width: 100%; min-width: 48px; padding: 0; border: 0; background: none; color: var(--text); font-variant-numeric: tabular-nums; }
  .night { display: flex; align-items: center; gap: 10px; margin: 0 12px; padding: 5px 6px 5px 13px; min-height: 38px; border: 1px solid var(--line); border-bottom: 0; background: var(--light-wash); color: var(--text); } .night > :global(svg) { color: var(--light-text); flex: none; }
  .night small { flex: none; margin-right: 4px; font-variant-numeric: tabular-nums; }
  .go { width: 32px; height: 32px; border-radius: 9px; display: grid; place-items: center; background: var(--button); color: var(--button-text); margin-left: 8px; flex: none; }
  .go:disabled { background: var(--press); color: var(--faint); opacity: 1; }
  .use { display: flex; align-items: center; gap: 7px; color: var(--faint); font-size: 0.93em; font-variant-numeric: tabular-nums; }
  circle { fill: none; stroke: var(--line-strong); stroke-width: 2; } circle.f { stroke: var(--soft); transform: rotate(-90deg); transform-origin: center; }
  .pics { display: flex; gap: 8px; flex-wrap: wrap; margin-bottom: 10px; }
  .pics div { position: relative; }
  .pics img { height: 62px; max-width: 130px; object-fit: cover; border-radius: 7px; border: 1px solid var(--line-strong); display: block; }
  .free { margin: 0; padding: 0 9px 8px; color: var(--warn); font-size: 0.93em; }
  .see { display: block; cursor: zoom-in; } .blind { margin: 0 0 9px; color: var(--warn); }
  .pics .off { position: absolute; top: -6px; right: -6px; width: 19px; height: 19px; display: grid; place-items: center; border-radius: 50%; background: var(--button); color: var(--button-text); }
  .pop { position: absolute; left: 0; right: 0; bottom: calc(100% + 7px); max-height: 290px; overflow-y: auto; }
  .nm { flex: none; max-width: 60%; } .about { color: var(--faint); }
  .queue { margin: 0 12px; max-height: 142px; overflow-y: auto; border: 1px solid var(--line); border-bottom: 0; background: var(--side); color: var(--soft); }
  .queue div { display: flex; align-items: center; gap: 4px; padding: 0 4px 0 13px; min-height: 35px; } .queue div + div { border-top: 1px solid var(--line); } .queue div > small { margin-right: 8px; flex: none; }
  small { color: var(--faint); }
</style>
