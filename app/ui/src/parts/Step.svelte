<script lang="ts">
  import type { Call, Problem, ToolEntry } from '../lib/types';
  import { app, many, span } from '../lib/store.svelte';
  import { args, label, near } from '../lib/steps';
  import { highlight, render } from '../lib/md';
  import Diff from './Diff.svelte';
  import Icon from './Icon.svelte';
  import Pic from './Pic.svelte';
  let { call, result, seen = '' }: { call: Call; result?: ToolEntry; seen?: string } = $props();
  const live = $derived(app.now);
  const running = $derived(!result && live.running && !!live.active[call.id]);
  const a = $derived(args(call));
  const l = $derived(label(call.name, a, result, result ? !!result.view?.skipped : live.running, seen));
  const what = $derived(['read', 'edit', 'write'].includes(call.name) ? near(l.what, app.meta?.project) : l.what);
  const refused = $derived(result?.view?.refused);
  let open = $state(false);
  const out = $derived(result?.output ?? live.output[call.id] ?? '');
  const helpers = $derived(live.helpers[call.id] ?? []);
  const showLive = $derived(running && (out.trim() || helpers.length));
  const v = $derived(result?.view);
  const job = $derived(v?.background ? live.processes.find((p) => p.id === v.background) : undefined);
  const errors = $derived<Problem[]>(v?.errors ?? []);
  let tail = $state<HTMLPreElement>();
  $effect(() => { out; if (tail && running) tail.scrollTop = tail.scrollHeight; });
</script>

<div class="step" class:running class:bad={result && !result.ok && !v?.skipped && call.name !== 'finish'}>
  <div class="top"><button class="line" onclick={() => (open = !open)} aria-expanded={open}>
    <span class="i"><Icon name={l.icon} size={15} /></span>
    <span class="verb">{l.verb}</span>
    {#if what}<span class="what cut" class:mono={l.code} title={l.what}>{what}</span>{/if}
    {#if v?.patch != null && result?.ok}<span class="mono n"><i class="a">+{v.added}</i> <i class="d">−{v.removed}</i></span>{/if}
    {#if call.name === 'search' && v?.read}<span class="note plain">{many(v.read, 'page')} read</span>{/if}
    {#if errors.length}<span class="note">{many(errors.length, 'new error')}</span>{/if}
    {#if refused}<span class="note">{v?.absent ? 'needed you' : 'you refused'}</span>{:else if v?.skipped}<span class="note plain">skipped</span>{:else if result && !result.ok && call.name !== 'finish'}<span class="note">{call.name === 'shell' && v?.exit != null ? `exit code ${v.exit}` : 'failed'}</span>{/if}
    {#if v?.background}<span class="note" class:plain={!job || job.running || job.stopped || job.exit === 0}>{!job || job.running ? 'in the background' : job.stopped ? 'stopped' : job.exit === 0 ? 'finished in the background' : `exit code ${job.exit}`}</span>{/if}
    {#if result && result.ms > 2000}<span class="ms">{span(result.ms)}</span>{/if}
    <span class="chev" class:open><Icon name="right" size={13} /></span>
  </button>{#if running && call.name === 'shell' && !a.background}<button class="btn small quiet aside" title="The command keeps running, and Ghost goes on with something else" onclick={() => app.do('set_aside', { id: app.meta!.id, call: call.id })}>Move to background</button>{:else if call.name === 'remember' && result?.ok && v?.note}{#if app.undone[result.id]}<span class="note plain">undone</span>{:else}<button class="btn small quiet" title="Takes this change to the notes back. Ghost is told" onclick={async () => { if ((await app.do('undo_note', { id: app.meta!.id, entry: result!.id })) !== undefined) app.undone[result!.id] = true; }}>Undo</button>{/if}{:else if job}<button class="btn small quiet" onclick={() => ((app.job = job.id), app.showStage('jobs'))}>Output</button>{/if}</div>
  {#if showLive && !open}
    <pre class="tail select" bind:this={tail}>{helpers.length ? helpers.slice(-4).join('\n') : out.slice(-1600)}</pre>
  {/if}
  {#if open}
    <div class="body">
      {#if call.name === 'shell' || call.name === 'process'}
        {#if a.command}<pre class="select cmd">{@html highlight(a.command, 'powershell')}</pre>{/if}
        {#if out}<pre class="select out">{out}</pre>{/if}
      {:else if v?.patch != null && result?.ok}
        {#if errors.length}<ul class="errs select">{#each errors as e}<li><span class="mono">{e.line}</span><div>{e.text}<code>{e.code}</code></div></li>{/each}</ul>{/if}
        <Diff patch={v.patch} />
      {:else if call.name === 'agent'}
        <div class="pad"><p class="ask">{a.prompt}</p>{#if result}<div class="md">{@html render(out)}</div>{:else}<pre class="select out">{helpers.join('\n')}</pre>{/if}</div>
      {:else if call.name === 'search' && v?.results}
        <ul class="pad found">{#each v.results as r}<li><button class="link" onclick={() => app.do('open_link', { url: r.url })}>{r.title || r.url}</button><small class="cut">{r.url.replace(/^https?:\/\/(www\.)?/, '')}{r.date ? `, ${r.date}` : ''}{r.read === false ? ', not opened' : ''}</small></li>{/each}</ul>
      {:else if call.name === 'remember' && result?.ok && v?.note}
        <dl class="pad select">
          {#if v.before}<dt>Before</dt><dd class:gone={!v.after}>{v.before.replace(/^- /, '')}</dd>{/if}
          {#if v.after}<dt>{v.before ? 'Now' : 'Note'}</dt><dd>{v.after.replace(/^- /, '')}</dd>{:else}<dt>Why</dt><dd>{v.why}</dd>{/if}
          <dt>For</dt><dd>{v.list === 'user' ? 'every project' : 'this project'}. <button class="link" onclick={() => ((app.section = 'memory'), (app.dialog = 'settings'))}>See all notes</button></dd>
        </dl>
      {:else if call.name === 'plan' && (v?.lines || v?.score)}
        {@const says = (s: any) => `${s.name}${s.value != null ? `, now ${s.value}` : ''}${s.target != null ? `, should reach ${s.target}` : ''}`}
        <dl class="pad select">
          {#each v.lines ?? [] as x}<dt>Stage</dt><dd>{x.stage}</dd>{#if x.before}<dt>Before</dt><dd class:gone={!x.after}>Done when {x.before}</dd>{/if}{#if x.after}<dt>{x.before ? 'Now' : 'Finish line'}</dt><dd>Done when {x.after}</dd>{/if}{/each}
          {#if v.score}{#if v.score.before}<dt>Before</dt><dd class:gone={!v.score.after}>{says(v.score.before)}<code>{v.score.before.command}</code></dd>{/if}{#if v.score.after}<dt>{v.score.before ? 'Now' : 'Score'}</dt><dd>{says(v.score.after)}<code>{v.score.after.command}</code></dd>{/if}{/if}
          {#if v.why}<dt>Why</dt><dd>{v.why}</dd>{/if}
          <dt></dt><dd class="hint">These only help Ghost to judge its work. To change them, just tell it.</dd>
        </dl>
      {:else}
        {#if !result && call.name !== 'plan'}<pre class="select out">{JSON.stringify(a, null, 2)}</pre>{/if}
        {#if result?.images.length}<div class="pad pics">{#each result.images as p}<Pic path={p} wide />{/each}</div>{/if}
        {#if out}<pre class="select out">{out}</pre>{/if}
      {/if}
    </div>
  {/if}
</div>

<style>
  .top { display: flex; align-items: center; gap: 6px; } .top .line { flex: 1; min-width: 0; }
  /* Only for commands that take a while. */
  .aside { animation: appear 0.2s 4s both; } @keyframes appear { from { opacity: 0; visibility: hidden; } }
  .line { display: flex; align-items: center; gap: 8px; width: 100%; min-height: 26px; padding: 1px 8px 1px 6px; margin-left: -6px; border-radius: 6px; color: var(--soft); }
  .line:hover { background: var(--hover); color: var(--text); }
  .i { color: var(--faint); display: grid; flex: none; }
  .verb { flex: none; max-width: 70%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .what { color: var(--soft); min-width: 0; } .line:hover .what { color: var(--text); }
  .n i { font-style: normal; } .a { color: var(--add); } .d { color: var(--del); }
  .n { flex: none; }
  .note { color: var(--danger); font-size: 0.92em; flex: none; } .note.plain { color: var(--faint); }
  .ms { color: var(--faint); font-size: 0.9em; font-variant-numeric: tabular-nums; flex: none; }
  .chev { color: var(--faint); opacity: 0; transition: transform 0.14s; display: grid; margin-left: auto; }
  .line:hover .chev, .line:focus-visible .chev, .chev.open { opacity: 1; }
  .chev.open { transform: rotate(90deg); }
  .running .i { color: var(--light); }
  .running .verb { color: var(--light-text); }
  .bad .i { color: var(--danger); }
  .body { margin: 3px 0 9px 23px; border: 1px solid var(--line); border-radius: var(--radius); overflow: hidden; background: var(--side); max-height: 460px; overflow-y: auto; }
  pre { margin: 0; font: 0.84em/1.6 var(--mono); white-space: pre-wrap; overflow-wrap: anywhere; }
  .cmd { padding: 9px 13px; border-bottom: 1px solid var(--line); }
  .out { padding: 9px 13px; color: var(--soft); }
  .tail { margin: 1px 0 7px 23px; max-height: 92px; overflow: hidden; color: var(--faint); }
  .pad { padding: 11px 13px; margin: 0; }
  .found li { display: flex; align-items: baseline; gap: 10px; min-width: 0; } .found .link { flex: none; max-width: 65%; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .pics { display: grid; gap: 8px; justify-items: start; padding-bottom: 2px; }
  .ask { margin: 0 0 11px; padding-bottom: 11px; border-bottom: 1px solid var(--line); color: var(--soft); white-space: pre-wrap; }
  ul { list-style: none; display: grid; gap: 6px; }
  .errs { margin: 0; padding: 9px 13px; border-bottom: 1px solid var(--line); }
  .errs li { display: flex; gap: 12px; } .errs .mono { color: var(--danger); min-width: 26px; text-align: right; line-height: 1.8; }
  code { display: block; font: 0.84em/1.5 var(--mono); color: var(--faint); overflow-wrap: anywhere; }
  small { color: var(--faint); overflow-wrap: anywhere; }
  .link:hover { text-decoration: underline; }
  dl { display: grid; grid-template-columns: auto 1fr; gap: 5px 14px; } dt { color: var(--faint); } dd { margin: 0; overflow-wrap: anywhere; } .gone { text-decoration: line-through; color: var(--soft); } .hint { color: var(--faint); }
</style>
