<script lang="ts">
  import { app, span } from '../lib/store.svelte';
  import Icon from './Icon.svelte';
  let { spent }: { spent: number } = $props();
  // Open by default, unless there is little room. What the user chooses is kept.
  let open = $state(localStorage.plan ? localStorage.plan === 'open' : innerHeight > 640);
  const live = $derived(app.now);
  const jobs = $derived(live.processes.filter((p) => p.running));
  const plan = $derived(app.meta?.plan ?? []);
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
  const show = $derived(plan.length > 0 && (live.running || done < plan.length));
</script>

{#if show || live.running || jobs.length}
  <div class="bar" class:open>
    <div class="head">
      {#if show}
        <button class="grow" onclick={() => ((open = !open), (localStorage.plan = open ? 'open' : 'closed'))} aria-expanded={open}>
          {#if !open}<span class="dots" aria-hidden="true">{#each plan.slice(0, 14) as p}<i class={p.status}></i>{/each}</span>{/if}
          <span class="cut">{open ? 'Tasks' : now ? now.text : 'All steps done'}</span>
          <span class="n">{done} of {plan.length}</span>
          <span class="c" class:open><Icon name="right" size={13} /></span>
        </button>
      {:else}<span class="grow quiet">{live.running ? 'Working' : ''}</span>{/if}
      {#if jobs.length}<button class="quiet jobs" title={jobs.map((p) => p.about || p.command).join('\n')} onclick={() => ((app.job = jobs.at(-1)!.id), app.showStage('jobs'))}>{jobs.length} running in the background</button>{/if}
      {#if live.running}<span class="time">{span(Math.max(1000, spent))}</span>{/if}
    </div>
    {#if open && show}
      <ol>{#each plan as p, i (p.text + '|' + plan.slice(0, i).filter((q) => q.text === p.text).length)}<li class={[p.status, fresh.has(p.text) && 'fresh']} use:follow={p.status === 'doing'}><span class="m">{#if p.status === 'done'}<Icon name="check" size={13} />{:else}<i class={p.status}></i>{/if}</span>{p.text}</li>{/each}</ol>
    {/if}
  </div>
{/if}

<style>
  .bar { margin: 0 12px; border: 1px solid var(--line); border-bottom: 0; border-radius: 10px 10px 0 0; background: var(--side); }
  .head { display: flex; align-items: center; gap: 14px; padding: 0 13px; min-height: 35px; }
  .head button { display: flex; align-items: center; gap: 10px; min-height: 35px; }
  .dots { display: flex; gap: 4px; flex: none; }
  i { width: 7px; height: 7px; border-radius: 50%; border: 1.5px solid var(--faint); display: block; }
  i.done { background: var(--faint); }
  i.doing { background: var(--light); border-color: var(--light); box-shadow: 0 0 8px var(--light); }
  .n, .time, .quiet { color: var(--faint); font-size: 0.93em; font-variant-numeric: tabular-nums; flex: none; }
  .quiet.grow { flex: 1; } .jobs:hover { color: var(--text); text-decoration: underline; text-underline-offset: 3px; }
  .c { display: grid; color: var(--faint); transform: rotate(-90deg); transition: transform 0.14s; } .c.open { transform: rotate(90deg); }
  ol { list-style: none; margin: 0; padding: 2px 13px 12px; display: grid; gap: 5px; max-height: 240px; overflow-y: auto; }
  li.fresh { animation: lit 2.4s ease-out; }
  @keyframes lit { 0%, 35% { background: var(--light-wash); box-shadow: 0 0 0 4px var(--light-wash); } }
  li { border-radius: 4px; display: flex; gap: 10px; align-items: baseline; color: var(--soft); }
  li.done { color: var(--faint); } li.doing { color: var(--text); }
  .m { width: 14px; display: grid; place-items: center; flex: none; align-self: center; }
</style>
