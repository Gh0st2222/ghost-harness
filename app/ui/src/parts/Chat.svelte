<script lang="ts">
  import { tick } from 'svelte';
  import { app, money, span } from '../lib/store.svelte';
  import { label } from '../lib/steps';
  import { render } from '../lib/md';
  import { pictures } from '../lib/pictures';
  import type { Entry, FileStat, ToolEntry } from '../lib/types';
  import AskCard from './AskCard.svelte';
  import Composer from './Composer.svelte';
  import GoBack from './GoBack.svelte';
  import Home from './Home.svelte';
  import Hours from './Hours.svelte';
  import Night from './Night.svelte';
  import Icon from './Icon.svelte';
  import Pic from './Pic.svelte';
  import PlanBar from './PlanBar.svelte';
  import Steps, { type Item } from './Steps.svelte';
  import Thought from './Thought.svelte';

  /** The files that stayed open when the conversation was condensed. */
  const kept = (f: string[] = []) => (f.length ? `. Still open: ${f.slice(0, 3).map((p) => p.split('/').pop()).join(', ')}${f.length > 3 ? ` and ${f.length - 3} more` : ''}` : '');
  type Part = { k: 'text'; id: string; text: string } | { k: 'steps'; id: string; items: Item[] } | { k: 'note'; id: string; text: string; icon: string } | { k: 'error'; id: string; text: string };
  type Turn = { id: string; user?: Extract<Entry, { type: 'user' }>; parts: Part[]; end?: Extract<Entry, { type: 'turn' }>; stopped: boolean };

  /** A line for what Ghost told the model by itself. */
  function said(text: string): { icon: string; text: string } {
    const jobs = [...text.matchAll(/^Background command "(.*)" \(sh_\w+\) (?:ended with exit code (-?\d+)|was stopped)/gm)];
    if (jobs.length) return { icon: 'terminal', text: jobs.map((j) => `“${j[1]}” ${j[2] === '0' ? 'finished' : j[2] ? `ended with exit code ${j[2]}` : 'was stopped'}`).join(', ') };
    if (text.includes('The app was updated to')) return { icon: 'check', text: 'Ghost was updated and carries on' };
    if (/The app started again, but|The update didn.t happen/.test(text)) return { icon: 'check', text: 'There was no update, so Ghost carries on' };
    const night = text.split('Ghost stopped working by itself: ')[1];
    if (night) return { icon: 'moon', text: `Ghost stopped working by itself: ${night.replace('</ghost>', '').trim()}` };
    if (text.includes('The user is asleep')) return { icon: 'moon', text: 'You’re asleep, so Ghost went on by itself' };
    if (text.includes('decide where this leads')) return { icon: 'check', text: 'Ghost asked it where its many commits lead' };
    return { icon: 'check', text: text.includes('Automatic check') ? 'Ghost asked for a last check against your request' : 'Ghost asked it to continue' };
  }

  const turns = $derived.by(() => {
    const results = new Map<string, ToolEntry>();
    for (const e of app.entries) if (e.type === 'tool') results.set(e.call_id, e);
    const out: Turn[] = [];
    let t: Turn | undefined;
    const seen: Record<string, string> = {};
    const now = (id: string) => t ?? (out.push((t = { id, parts: [], stopped: false })), t);
    for (const e of app.entries) {
      if (e.type === 'user' && !e.auto) {
        t = undefined;
        now(e.id).user = e;
      } else if (e.type === 'user') {
        // Each round while you sleep, and what follows an update, has its own time, cost and changes.
        if (t?.end && /The user is asleep|^<ghost>\nThe (app|update) /.test(e.text)) t = undefined;
        now(e.id).parts.push({ k: 'note', id: e.id, ...said(e.text) });
      }
      else if (e.type === 'assistant') {
        const p = now(e.id).parts;
        if (e.stopped) t!.stopped = true;
        const put = (...items: Item[]) => {
          const last = p.at(-1);
          if (last?.k === 'steps') last.items.push(...items);
          else if (items.length) p.push({ k: 'steps', id: items[0].id, items });
        };
        if (e.reasoning.trim() && (e.think_ms > 1500 || (!e.text && !e.calls.length))) put({ id: e.id + 'r', thought: e.reasoning, ms: e.think_ms });
        if (e.text.trim()) p.push({ k: 'text', id: e.id, text: e.text });
        // The road map shows the plan already. Only what Ghost wants to be measured by is a step of its own.
        put(...e.calls.filter((c) => c.name !== 'plan' || results.get(c.id)?.view).map((call) => {
          const result = results.get(call.id);
          const c = { id: call.id, call, result, seen: seen[call.name] };
          if (result?.ok && (call.name === 'browser' || call.name === 'screen')) seen[call.name] = result.output;
          return c;
        }));
      } else if (e.type === 'summary') now(e.id).parts.push({ k: 'note', id: e.id, icon: 'book', text: 'Condensed the conversation so far to make room' + kept(e.kept) });
      else if (e.type === 'error') now(e.id).parts.push({ k: 'error', id: e.id, text: e.text });
      else if (e.type === 'turn') {
        now(e.id).end = e;
      }
    }
    return out;
  });

  const live = $derived(app.now);
  const busyStep = $derived(Object.keys(live.active).length > 0);
  let box = $state<HTMLDivElement>();
  let stick = true;
  let away = $state(false);
  let shown = '';
  $effect(() => {
    void [app.entries, live.text, live.reasoning, live.active, live.asks, live.notice, live.writing];
    const jump = shown !== (app.meta?.id ?? '');
    if (jump) ((shown = app.meta?.id ?? ''), (stick = true));
    if (stick) tick().then(() => (box && (box.scrollTop = box.scrollHeight), fill()));
    app.atEnd = stick;
  });
  /** The part before joins above, and what the user looks at stays where it is. */
  async function older() {
    if (!box || !app.early.count) return;
    const seen = [...box.querySelectorAll('article')].find((a, i, l) => (i > 0 || l.length === 1) && a.getBoundingClientRect().bottom > 0);
    const [top, left] = [seen?.getBoundingClientRect().top ?? 0, box.scrollHeight - box.scrollTop];
    if (!(await app.older())) return;
    await tick();
    if (stick) box.scrollTop = box.scrollHeight;
    else if (seen?.isConnected) box.scrollTop += seen.getBoundingClientRect().top - top;
    else box.scrollTop = box.scrollHeight - left;
    fill();
  }
  /** Many steps fold into one line, so a part can be too short to scroll. */
  function fill() {
    if (box && app.early.count && (box.scrollTop < 800 || box.scrollHeight < box.clientHeight + 200)) older();
  }
  function scrolled() {
    if (!box) return;
    const gap = box.scrollHeight - box.scrollTop - box.clientHeight;
    stick = gap < 60;
    away = gap > 400;
    app.atEnd = stick;
    fill();
  }

  let tick1 = $state(0);
  $effect(() => {
    if (!live.running) return;
    const t = setInterval(() => tick1++, 1000);
    return () => clearInterval(t);
  });
  const spent = $derived(tick1 >= 0 && live.since ? Date.now() - live.since : 0);

  async function clicked(e: MouseEvent) {
    const el = e.target as HTMLElement;
    if (el instanceof HTMLImageElement && el.dataset.path) return void (app.zoom = { src: el.src, path: el.dataset.path });
    const copy = el.closest<HTMLElement>('[data-copy]');
    if (copy) {
      await navigator.clipboard.writeText(copy.closest('.code')!.querySelector('code')!.textContent!);
      copy.textContent = 'Copied';
      setTimeout(() => (copy.textContent = 'Copy'), 1400);
    }
    const a = el.closest('a');
    if (a) {
      e.preventDefault();
      const u = a.getAttribute('href') ?? '';
      if (/^(https?:|mailto:)/.test(u)) app.do('open_link', { url: u });
      else if (app.meta) app.do('open_path', { path: /^([a-z]:|\\\\)/i.test(u) ? u : app.meta.project + '\\' + decodeURI(u).replace(/\//g, '\\') });
    }
  }
  const sum = (f: FileStat[], k: 'added' | 'removed') => f.reduce((n, x) => n + x[k], 0);
  const say = (t: Turn) => t.parts.filter((p) => p.k === 'text').map((p) => p.text).join('\n\n');
</script>

<section class="chat">
  {#if !app.meta}
    <Home />
  {:else}
    <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
    <div class="scroll" bind:this={box} use:pictures onloadcapture={() => stick && box && (box.scrollTop = box.scrollHeight)} onscroll={scrolled} onclick={clicked}>
      <div class="col">
        {#if app.early.count}<button class="note before" onclick={older}>Earlier messages are loading</button>{/if}
        {#each turns as t, i (t.id)}
          {@const last = i === turns.length - 1}
          <article class:old={!last}>
            {#if t.user}
              <div class="user">
                {#if t.user.images.length}<div class="pics">{#each t.user.images as p}<Pic path={p} />{/each}</div>{/if}
                <div class="line">
                  {#if app.back !== t.user.id && !live.running}<button class="icon tools" title="Go back to here and edit" aria-label="Go back to here and edit" onclick={() => (app.back = t.user!.id)}><Icon name="undo" size={14} /></button>{/if}
                  <div class="said select" title={new Date(t.user.ts).toLocaleString()}>{t.user.text}</div>
                </div>
                {#if app.back === t.user.id && !live.running}
                  <GoBack entry={t.user.id} close={() => (app.back = '')} />
                {/if}
              </div>
            {/if}
            {#each t.parts as p (p.id)}
              {#if p.k === 'text'}<div class="md">{@html render(p.text)}</div>
              {:else if p.k === 'steps'}<Steps items={p.items} done={!!t.end || !last || p !== t.parts.at(-1)} />
              {:else if p.k === 'note'}<div class="note"><Icon name={p.icon} size={14} />{p.text}</div>
              {:else}<div class="error select" role="alert"><Icon name="warn" /><span>{p.text}</span>{#if last && !live.running}<button class="btn small" onclick={() => app.send('Continue from where you stopped.', [])}>Try again</button>{/if}</div>{/if}
            {/each}
            {#if last && live.running}
              {#if live.reasoning && !live.text}<Thought text={live.reasoning} live />{/if}
              {#if live.text}<div class="md writing">{@html render(live.text, false)}</div>{/if}
              {#if live.notice}<div class="note"><Icon name="reload" size={14} />{live.notice}</div>{/if}
              {#if live.writing && !busyStep}<div class="now">{label(live.writing.name, {}, undefined, true).verb}{live.writing.size > 400 ? `, ${Math.round(live.writing.size / 100) / 10}k characters so far` : ''}</div>
              {:else if !live.text && !live.reasoning && !busyStep && !live.asks.length && !live.notice && !app.meta?.away?.rest}<div class="now">{spent < 4000 ? 'Starting' : 'Waiting for the model'}</div>{/if}
            {/if}
            {#if t.end}
              <footer>
                {#if t.end.files.length}
                  <button class="files" onclick={() => app.showStage('changes', t.end!.id)}>{t.end.files.length} file{t.end.files.length === 1 ? '' : 's'} changed {#if sum(t.end.files, 'added') || sum(t.end.files, 'removed')}<span class="mono"><i class="a">+{sum(t.end.files, 'added')}</i> <i class="d">−{sum(t.end.files, 'removed')}</i></span>{/if}</button>
                {/if}
                {#if last}<button class="took" title="See where the time went" onclick={() => (app.hours = !app.hours)}>{t.stopped ? 'Stopped after' : 'Took'} {span(t.end.ms)}</button>{:else}<span>{t.stopped ? 'Stopped after' : 'Took'} {span(t.end.ms)}</span>{/if}
                {#if t.end.pro}<span class="pro-receipt" title="Included in Ghost Pro. This turn used your plan's AI; Settings shows how much of each limit is used.">Included in Ghost Pro</span>{:else if t.end.cost > 0}<span>{money(t.end.cost)}</span>{/if}
                {#if say(t)}<button class="icon" aria-label="Copy the answer" title="Copy the answer" onclick={() => (navigator.clipboard.writeText(say(t)), app.say('Copied.'))}><Icon name="copy" size={14} /></button>{/if}
                {#if !app.meta.copy && !live.running}<button class="icon later" aria-label="Go on from here in a new session" title="Go on from here in a new session" onclick={() => app.fork(t.end!.id)}><Icon name="split" size={14} /></button>{/if}
                {#if t.end.no_undo}<span class="wide">This turn can’t be undone: {t.end.no_undo}.</span>{/if}
              </footer>
            {/if}
          </article>
        {/each}
      </div>
    </div>
    <div class="dock">
      {#if away}<button class="down icon" aria-label="Jump to the newest message" onclick={() => box?.scrollTo({ top: box.scrollHeight, behavior: 'smooth' })}><Icon name="down" /></button>{/if}
      <div class="col">
        {#each live.asks.slice(0, 1) as a (a.id)}<AskCard ask={a} more={live.asks.length - 1} />{/each}
        {#if app.meta.slept && !app.meta.away}<Night />{/if}
        {#if app.hours}<Hours />{/if}
        <PlanBar {spent} />
        <Composer />
      </div>
    </div>
  {/if}
</section>

<style>
  .chat { display: flex; flex-direction: column; min-height: 0; position: relative; }
  .scroll { flex: 1; overflow-y: auto; padding: 10px 26px 22px; scrollbar-gutter: stable; }
  .col { max-width: 760px; margin: 0 auto; }
  article { padding-bottom: 20px; }
  article.old { content-visibility: auto; contain-intrinsic-size: auto 300px; }
  article > :global(*) { margin-bottom: 8px; }
  .user { display: flex; flex-direction: column; align-items: flex-end; margin: 0 0 14px; }
  .user > :global(*) { max-width: 100%; }
  .line { display: flex; align-items: flex-start; justify-content: flex-end; gap: 4px; max-width: 86%; }
  .said { background: var(--raise); border-radius: 14px; padding: 9px 14px; white-space: pre-wrap; overflow-wrap: anywhere; min-width: 0; max-height: 320px; overflow-y: auto; font-size: 1.04em; }
  .pics { display: flex; flex-wrap: wrap; justify-content: flex-end; gap: 8px; margin-bottom: 8px; }
  .tools { opacity: 0; margin-top: 4px; }
  .user:hover .tools, .tools:focus-visible { opacity: 1; }
  .note, .now { display: flex; align-items: center; gap: 8px; color: var(--faint); min-height: 24px; }
  .now { color: var(--light-text); animation: breathe 2.4s steps(4) infinite; }
  /* In steps, because a smooth one makes the graphics card draw the window sixty times a second, all day. */
  @keyframes breathe { 50% { opacity: 0.45; } }
  .writing > :global(:last-child)::after { content: ''; display: inline-block; width: 0.5em; height: 1em; margin-left: 3px; vertical-align: -0.14em; border-radius: 2px; background: var(--light); box-shadow: 0 0 12px var(--light); animation: breathe 1.2s steps(3) infinite; }
  .writing > :global(:is(.code, .table, ul, ol):last-child)::after { display: none; }
  .error { display: flex; align-items: flex-start; gap: 10px; padding: 10px 12px; border: 1px solid color-mix(in srgb, var(--danger) 45%, transparent); border-radius: var(--radius); }
  .error > :global(svg) { color: var(--danger); flex: none; margin-top: 3px; }
  .error span { flex: 1; overflow-wrap: anywhere; }
  footer { display: flex; align-items: center; flex-wrap: wrap; gap: 4px 14px; color: var(--faint); font-size: 0.9em; min-height: 26px; font-variant-numeric: tabular-nums; }
  .took:hover { color: var(--text); text-decoration: underline; text-underline-offset: 3px; } .before { margin: 0 auto 14px; }
  .later { margin-left: -10px; }
  .wide { flex-basis: 100%; }
  .files { color: var(--text); border: 1px solid var(--line-strong); border-radius: 7px; padding: 2px 9px; }
  .files:hover { background: var(--hover); }
  i { font-style: normal; } .a { color: var(--add); } .d { color: var(--del); }
  .dock { padding: 0 26px 14px; position: relative; flex: none; padding-right: 37px; }
  .down { position: absolute; right: 24px; top: -40px; border-radius: 50%; background: var(--float); border: 1px solid var(--line-strong); box-shadow: var(--shadow); } .down:hover:not(:disabled) { background: var(--press); }
</style>
