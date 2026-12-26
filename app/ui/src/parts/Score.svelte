<script lang="ts">
  import { span } from '../lib/store.svelte';
  import type { Score } from '../lib/types';
  /** `extra` is the time worked since the engine last counted. */
  let { score, extra = 0 }: { score: Score; extra?: number } = $props();
  const W = 132, H = 26, PAD = 5;
  const show = (n: number) => n.toLocaleString('en', { maximumFractionDigits: 2 });
  const last = $derived(score.points.at(-1));
  const now = $derived(score.worked + extra);
  const still = $derived(now - score.moved);
  /** Only worked time counts, so a night without work isn't a long flat line. */
  const line = $derived.by(() => {
    const l = score.points;
    const end = Math.max(now, 1), start = l[0]?.at ?? 0;
    const all = [...l.map((p) => p.value), ...(score.target == null ? [] : [score.target])];
    const low = Math.min(...all), high = Math.max(...all);
    const x = (at: number) => PAD + ((at - start) / Math.max(1, end - start)) * (W - 2 * PAD);
    const y = (v: number) => (high === low ? H / 2 : H - PAD - ((v - low) / (high - low)) * (H - 2 * PAD));
    const dots = l.map((p) => ({ x: x(p.at), y: y(p.value), p }));
    if (last) dots.push({ x: x(end), y: y(last.value), p: { ...last, at: end } });
    return { dots, goal: score.target == null ? null : y(score.target) };
  });
  let at = $state(-1);
  const hit = $derived(at < 0 ? null : line.dots[at]);
  function near(e: PointerEvent) {
    const x = e.clientX - (e.currentTarget as Element).getBoundingClientRect().left;
    at = line.dots.reduce((b, d, i) => (Math.abs(d.x - x) < Math.abs(line.dots[b].x - x) ? i : b), 0);
  }
  const hours = (ms: number) => span(ms).replace(/ \d+s$/, '');
</script>

{#if last}
  <div class="score" title={hit ? undefined : `Measured with: ${score.command}`}>
    <span class="name cut">{score.name}</span>
    <span class="v">{show(hit ? hit.p.value : last.value)}{#if score.target != null}{' '}<small>of {show(score.target)}</small>{/if}</span>
    {#if score.points.length > 1 || score.target != null}
      <svg width={W} height={H} role="img" aria-label="{score.name}: {score.points.slice(-12).map((p) => show(p.value)).join(', ')}" onpointermove={near} onpointerleave={() => (at = -1)}>
        {#if line.goal != null}<line x1={PAD} x2={W - PAD} y1={line.goal} y2={line.goal} class="goal" />{/if}
        <polyline points={line.dots.map((d) => `${d.x},${d.y}`).join(' ')} />
        {#if hit}<line x1={hit.x} x2={hit.x} y1="0" y2={H} class="at" />{/if}
        {#if line.dots.length}{@const d = hit ?? line.dots.at(-1)!}<circle cx={d.x} cy={d.y} r="4" />{/if}
      </svg>
    {/if}
    <small class="cut" class:warn={score.trouble}>{#if hit}after {hours(Math.max(1000, hit.p.at))} of work{:else if score.trouble}can’t be measured right now{:else if still > 30 * 60000}same for {hours(still)} of work{/if}</small>
  </div>
{/if}

<style>
  .score { display: flex; align-items: center; gap: 12px; margin: 0 13px; padding: 7px 0 8px; border-top: 1px solid var(--line); min-width: 0; }
  .name { color: var(--soft); flex: 0 1 auto; min-width: 0; }
  .v { color: var(--text); font-weight: 600; font-variant-numeric: tabular-nums; flex: none; } .v small { font-weight: 400; margin-left: 4px; }
  small { color: var(--faint); font-size: 0.93em; font-variant-numeric: tabular-nums; min-width: 0; } small.warn { color: var(--warn); }
  svg { flex: none; }
  polyline { fill: none; stroke: var(--light); stroke-width: 2; stroke-linejoin: round; stroke-linecap: round; }
  circle { fill: var(--light); stroke: var(--side); stroke-width: 2; }
  .goal { stroke: var(--faint); stroke-width: 1; stroke-dasharray: 3 3; } .at { stroke: var(--line-strong); }
</style>
