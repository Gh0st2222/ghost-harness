<script lang="ts">
  import { app, span, busy } from '../lib/store.svelte';
  import { doing } from '../lib/doing';
  import type { Leg } from '../lib/types';
  import Icon from './Icon.svelte';
  import Score from './Score.svelte';
  let { spent }: { spent: number } = $props();
  // One line, so the chat has the room. What the user chooses is kept.
  let open = $state(localStorage.plan === 'open');
  let wide = $state(0);
  const live = $derived(app.now);
  const jobs = $derived(live.processes.filter(busy));
  const plan = $derived(app.meta?.plan ?? []);
  /** The road map, when the goal is larger than one task list. */
  const road = $derived(app.meta?.stages ?? []);
  const past = $derived(road.filter((s) => s.status === 'done'));
  const at = $derived(road.find((s) => s.status === 'doing') ?? road.find((s) => s.status === 'todo'));
  let all = $state(false);
  const now2 = $derived(spent >= 0 && live.running ? doing(live, app.meta?.away ?? null) : null);
  /** Steps follow each other quickly. Only what lasts is worth reading. */
  const age = $derived(now2 && spent >= 0 ? Date.now() - now2.since : 0);
  const what = $derived(now2 && (age >= 4000 || app.meta?.away?.rest) ? now2.text : 'Working');
  // Reads `spent`, which counts on every second while Ghost works.
  const took = (s: Leg) => s.ms + (spent > 0 && live.running && s.since ? Math.max(0, Date.now() - s.since) : 0);
  const score = $derived(app.meta?.score ?? null);
  const hours = (ms: number) => (ms < 60000 ? '' : span(ms).replace(/ \d+s$/, ''));
  const done = $derived(plan.filter((p) => p.status === 'done').length);
  const now = $derived(plan.find((p) => p.status === 'doing') ?? plan.find((p) => p.status === 'todo'));
  let known: { id?: string; texts: Set<string> } = { texts: new Set() };
  /** Steps that joined or were reworded after the list was first shown. They light up once. */
  let fresh = $state.raw(new Set<string>());
  $effect(() => {
    const [id, texts] = [app.meta?.id, plan.map((p) => p.text)];
    if (known.id === id && texts.length === known.texts.size && texts.every((x) => known.texts.has(x))) return;
    fresh = new Set(known.id === id && known.texts.size ? texts.filter((x) => !known.texts.has(x)) : []);
    known = { id, texts: new Set(texts) };
  });
  const follow = (n: HTMLElement, doing: boolean) => {
    const go = (is: boolean) => is && n.scrollIntoView({ block: 'nearest' });
    go(doing);
    return { update: go };
  };
  const show = $derived((plan.length > 0 && (live.running || done < plan.length)) || (road.length > 0 && (live.running || past.length < road.length)) || (!!score?.points.length && live.running));
  /** Two stages can have the same name. */
  const key = (l: { text: string }[], i: number) => l[i].text + '|' + l.slice(0, i).filter((q) => q.text === l[i].text).length;
</script>

{#snippet tasks(cls = '')}
  <ol class={cls}>{#each plan as p, i (key(plan, i))}<li class={[p.status, fresh.has(p.text) && 'fresh']} use:follow={p.status === 'doing'}><span class="m">{#if p.status === 'done'}<Icon name="check" size={13} />{:else}<i class={p.status}></i>{/if}</span>{p.text}</li>{/each}</ol>
{/snippet}
{#snippet leg(s: Leg)}
  <span class="m">{#if s.status === 'done'}<Icon name="check" size={13} />{:else}<i class={s.status}></i>{/if}</span><span class="grow">{s.text}</span>{#if hours(took(s))}<small class:late={s.late > 0 && s.status === 'doing'} title={s.late > 0 && s.status === 'doing' ? 'This takes long. Ghost was told to finish it and move on.' : 'Time Ghost worked on it'}>{hours(took(s))}</small>{/if}
{/snippet}

{#if show || live.running || jobs.length}
  <div class="bar" class:open bind:clientWidth={wide}>
    <div class="head">
      {#if show}
        <button class="grow" onclick={() => ((open = !open), (localStorage.plan = open ? 'open' : 'closed'))} aria-expanded={open}>
          {#if !open}<span class="dots" aria-hidden="true">{#each (road.length ? road : plan).slice(0, 14) as p}<i class={p.status}></i>{/each}</span>{/if}
          <span class="cut">{open ? (road.length ? 'Road map' : 'Tasks') : now ? now.text : at ? at.text : 'All steps done'}</span>
          <span class="n">{#if !open && score?.points.length}{score.name} {score.points.at(-1)!.value.toLocaleString('en', { maximumFractionDigits: 2 })}{score.target != null ? ` of ${score.target.toLocaleString('en')}` : ''}, {/if}{#if road.length}{past.length} of {road.length} stages{:else}{done} of {plan.length}{/if}</span>
          <span class="c" class:open><Icon name="right" size={13} /></span>
        </button>
      {:else}<span class="grow quiet cut doing" title={now2?.about || undefined}>{#if live.running}{what}{#if age >= 4000}<span class="for">{span(age)}</span>{/if}{/if}</span>{/if}
      {#if show && live.running && wide > 560}<span class="quiet doing beside" title={now2?.about || undefined}><span class="cut">{what}</span>{#if age >= 4000}<span class="for">{span(age)}</span>{/if}</span>{/if}
      {#if jobs.length}<button class="quiet jobs" title={jobs.map((p) => p.about || p.command).join('\n')} onclick={() => ((app.job = jobs.at(-1)!.id), app.showStage('jobs'))}>{jobs.length} {wide > 700 ? 'running ' : ''}in the background</button>{/if}
      {#if live.running}<button class="time" title="See where the time went" aria-expanded={app.hours} onclick={() => (app.hours = !app.hours)}>{span(Math.max(1000, spent))}</button>{/if}
    </div>
    {#if show && live.running && wide <= 560}<div class="line doing quiet" title={now2?.about || undefined}><span class="cut">{what}</span>{#if age >= 4000}<span class="for">{span(age)}</span>{/if}</div>{/if}
    {#if open && show}
      {#if road.length}
        <ol class="road">
          {#if past.length > 2}<li class="done"><button onclick={() => (all = !all)} aria-expanded={all}><span class="m"><Icon name="check" size={13} /></span>{past.length} stages done<span class="c" class:open={all}><Icon name="right" size={12} /></span></button><small title="Time Ghost worked on them">{hours(past.reduce((n, s) => n + s.ms, 0))}</small></li>{/if}
          {#each road as s, i (key(road, i))}{#if s.status !== 'done' || past.length < 3 || all}<li class={s.status} title={s.done_when && s !== at ? `Done when ${s.done_when}` : undefined}>{@render leg(s)}</li>{#if s === at && s.done_when}<li class="aim">Done when {s.done_when}</li>{/if}{#if s === at && plan.length}<li class="in">{@render tasks('sub')}</li>{/if}{/if}{/each}
        </ol>
      {:else if plan.length}{@render tasks()}{/if}
      {#if score}<Score {score} extra={spent > 0 && live.running && score.since ? Math.max(0, Date.now() - score.since) : 0} />{/if}
    {/if}
  </div>
{/if}

<style>
  .bar { margin: 0 12px; border: 1px solid var(--line); border-bottom: 0; border-radius: 10px 10px 0 0; background: var(--side); }
  .head { display: flex; align-items: center; gap: 14px; padding: 0 13px; min-height: 32px; }
  .head button { display: flex; align-items: center; gap: 10px; min-height: 32px; } .beside { display: flex; align-items: baseline; flex: 0 1 auto; max-width: 42%; } .beside .cut { min-width: 0; }
  .doing { min-width: 0; } .for { margin-left: 10px; color: var(--soft); flex: none; } .time:hover { color: var(--text); text-decoration: underline; text-underline-offset: 3px; }
  .line { display: flex; align-items: baseline; padding: 0 13px 8px; min-width: 0; } .line .cut { min-width: 0; }
  .dots { display: flex; gap: 4px; flex: none; }
  i { width: 7px; height: 7px; border-radius: 50%; border: 1.5px solid var(--faint); display: block; }
  i.done { background: var(--faint); }
  i.doing { background: var(--light); border-color: var(--light); box-shadow: 0 0 8px var(--light); }
  .n, .time, .quiet { color: var(--faint); font-size: 0.93em; font-variant-numeric: tabular-nums; flex: none; }
  .quiet.grow { flex: 1; } .jobs:hover { color: var(--text); text-decoration: underline; text-underline-offset: 3px; }
  .c { display: grid; color: var(--faint); transform: rotate(-90deg); transition: transform 0.14s; } .c.open { transform: rotate(90deg); }
  ol { list-style: none; margin: 0; padding: 2px 13px 12px; display: grid; gap: 5px; max-height: min(240px, 30vh); overflow-y: auto; }
  li.fresh { animation: lit 2.4s ease-out; }
  @keyframes lit { 0%, 35% { background: var(--light-wash); box-shadow: 0 0 0 4px var(--light-wash); } }
  li { border-radius: 4px; display: flex; gap: 10px; align-items: baseline; color: var(--soft); }
  li.done { color: var(--faint); } li.doing { color: var(--text); }
  .road { gap: 7px; } .road > .doing { font-weight: 600; } .road > li > .grow { flex: 1; min-width: 0; }
  .road button { display: flex; gap: 10px; align-items: center; flex: 1; text-align: left; } .road button:hover { color: var(--soft); }
  .road small { color: var(--faint); font-weight: 400; font-variant-numeric: tabular-nums; flex: none; } .road small.late { color: var(--warn); }
  .aim { padding-left: 24px; margin-top: -4px; color: var(--soft); overflow-wrap: anywhere; }
  .in { display: block; } .sub { padding: 0 0 4px 24px; max-height: none; }
  .m { width: 14px; display: grid; place-items: center; flex: none; align-self: center; }
</style>
