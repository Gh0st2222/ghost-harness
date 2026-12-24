<script lang="ts">
  import { untrack } from 'svelte';
  import { invoke } from '@tauri-apps/api/core';
  import { app, span } from '../lib/store.svelte';
  import { highlight } from '../lib/md';
  import type { Job } from '../lib/types';
  import Icon from './Icon.svelte';
  const live = $derived(app.now);
  const id = app.meta!.id;
  const jobs = $derived([...live.processes].reverse());
  const now = $derived(jobs.find((j) => j.id === app.job) ?? jobs.find((j) => j.running) ?? jobs[0]);
  let out = $state('');
  let time = $state(Date.now());
  let box = $state<HTMLPreElement>();
  let stick = true;
  /** The page a dev server says it is at. */
  const url = $derived(out.match(/https?:\/\/(?:localhost|127\.0\.0\.1|\[::1\])(?::\d+)?[^\s'"<>)\]]*/)?.[0]);

  // Asked for only while someone looks, so a noisy server costs nothing the rest of the time.
  $effect(() => {
    const [job, running] = [now?.id, now?.running];
    if (!job) return;
    let known: number | null = null;
    let over = false;
    stick = true;
    const look = async () => {
      const r = await invoke<{ text: string; size: number } | null>('job_output', { id, job, known }).catch(() => null);
      if (over || !r) return;
      ((out = r.text), (known = r.size));
      requestAnimationFrame(() => stick && box && (box.scrollTop = box.scrollHeight));
    };
    out = '';
    look();
    // The last lines can arrive just after the end.
    const t = running ? setInterval(look, 700) : setTimeout(look, 900);
    return () => ((over = true), clearInterval(t), clearTimeout(t));
  });
  $effect(() => {
    if (!jobs.some((j) => j.running)) return;
    time = Date.now();
    const t = setInterval(() => (time = Date.now()), 1000);
    return () => clearInterval(t);
  });
  // A command that just started is the one to look at.
  let newest = untrack(() => jobs[0]?.id);
  $effect(() => {
    if (jobs[0]?.id !== newest) ((newest = jobs[0]?.id), (app.job = ''));
  });
  const how = (j: Job) => (j.running ? 'running' : j.stopped ? 'stopped' : j.exit === 0 ? 'finished' : `exit code ${j.exit}`);
  async function open() {
    app.showStage('browser');
    await app.do('browser_open', { id, url });
  }
</script>

<div class="jobs">
  {#if now}
    <div class="list" role="listbox" aria-label="Background commands">
      {#each jobs as j (j.id)}
        <div class="row" class:on={j.id === now.id}>
          <button class="pick" role="option" aria-selected={j.id === now.id} onclick={() => (app.job = j.id)}>
            <i class={j.running ? 'run' : j.stopped || j.exit === 0 ? '' : 'bad'}></i>
            <span class="cut grow">{j.about || j.command}</span>
            <small class:bad={!j.running && !j.stopped && j.exit !== 0}>{how(j)}</small><small>{span(Math.max(1000, j.running ? time - j.since : j.seconds * 1000))}</small>
          </button>
          {#if j.running}<button class="btn small quiet" onclick={() => app.do('stop_job', { id, job: j.id })}>Stop</button>{/if}
        </div>
      {/each}
      {#if jobs.some((j) => !j.running)}<button class="btn small quiet clear" onclick={() => app.do('clear_jobs', { id })}>Clear finished</button>{/if}
    </div>
    <pre class="cmd select">{@html highlight(now.command, 'powershell')}</pre>
    {#if url && now.running}<div class="at"><span class="mono cut grow">{url}</span><button class="btn small" onclick={open}><Icon name="globe" size={14} />Open here</button><button class="btn small quiet" onclick={() => app.do('open_link', { url })}>In your browser</button></div>{/if}
    <pre class="out select" bind:this={box} onscroll={() => box && (stick = box.scrollHeight - box.scrollTop - box.clientHeight < 40)}>{out || (now.running ? 'No output yet.' : 'It wrote nothing.')}</pre>
  {:else}
    <p>Nothing runs in the background. Servers and long jobs that Ghost starts appear here, with their output.</p>
  {/if}
</div>

<style>
  .jobs { flex: 1; min-height: 0; display: flex; flex-direction: column; }
  .list { padding: 8px; max-height: 40%; overflow-y: auto; flex: none; border-bottom: 1px solid var(--line); }
  .row { padding: 0 5px 0 0; gap: 4px; }
  .pick { flex: 1; min-width: 0; display: flex; align-items: center; gap: 10px; min-height: 32px; padding: 0 5px 0 9px; }
  i { width: 7px; height: 7px; border-radius: 50%; border: 1.5px solid var(--faint); flex: none; }
  i.run { background: var(--light); border-color: var(--light); box-shadow: 0 0 8px var(--light); } i.bad { border-color: var(--danger); }
  small { color: var(--faint); font-variant-numeric: tabular-nums; flex: none; } small.bad { color: var(--danger); }
  .clear { margin: 4px 0 0; }
  pre { margin: 0; font: 0.84em/1.6 var(--mono); white-space: pre-wrap; overflow-wrap: anywhere; }
  .cmd { padding: 9px 16px; border-bottom: 1px solid var(--line); max-height: 110px; overflow-y: auto; flex: none; }
  .at { display: flex; align-items: center; gap: 8px; padding: 6px 9px 6px 16px; border-bottom: 1px solid var(--line); flex: none; }
  .out { flex: 1; min-height: 0; overflow-y: auto; padding: 11px 16px 16px; color: var(--soft); }
  p { color: var(--soft); padding: 18px 20px; margin: 0; }
</style>
