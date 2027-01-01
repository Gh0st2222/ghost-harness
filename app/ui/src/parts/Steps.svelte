<script lang="ts" module>
  import type { Call, ToolEntry } from '../lib/types';
  /** A step, or what it thought before one. */
  export type Item = { id: string; call: Call; result?: ToolEntry; seen?: string } | { id: string; thought: string; ms: number };
</script>

<script lang="ts">
  import { span } from '../lib/store.svelte';
  import Icon from './Icon.svelte';
  import Step from './Step.svelte';
  import Thought from './Thought.svelte';
  let { items, done }: { items: Item[]; done: boolean } = $props();
  let all = $state(false);
  const calls = $derived(items.filter((c) => 'call' in c));
  const many = $derived(done ? items.length > 2 : items.length > 4);
  // Finished work folds to one line, except for what Ghost noted and what it wants to be measured by. Running work shows its newest steps.
  const shown = $derived(all || !many ? items : done ? calls.filter((c) => (c.call.name === 'remember' || (c.call.name === 'plan' && c.result?.view)) && c.result?.ok) : items.slice(-3));
  const sum = $derived.by(() => {
    const n = (...names: string[]) => calls.filter((c) => names.includes(c.call.name)).length;
    const files = new Set(calls.filter((c) => (c.call.name === 'edit' || c.call.name === 'write') && c.result?.ok).map((c) => c.result!.view?.path)).size;
    const looks = new Set(calls.filter((c) => c.call.name === 'read').map((c) => c.call.args)).size, finds = n('grep', 'glob');
    const s = (k: number, one: string, more: string) => (k ? (k === 1 ? one : more.replace('#', String(k))) : '');
    const bits = [
      s(files, 'edited a file', 'edited # files'), s(n('shell'), 'ran a command', 'ran # commands'), s(looks, 'read a file', 'read # files'), s(finds, 'searched the files', 'searched the files # times'),
      s(n('search', 'fetch'), 'looked on the web', 'looked on the web # times'), s(n('browser'), 'used the browser', 'took # steps in the browser'), s(n('screen'), 'used a window', 'took # steps in a window'), s(n('agent'), 'asked a helper', 'asked # helpers'),
    ].filter(Boolean);
    const t = bits.slice(0, 4).join(', ');
    const left = calls.filter((c) => c.result?.view?.absent).length;
    if (t && left) return `${t[0].toUpperCase() + t.slice(1)}, ${left === 1 ? 'one step' : `${left} steps`} needed you`;
    return t ? t[0].toUpperCase() + t.slice(1) : calls.length ? `Took ${calls.length} steps` : `Thought for ${span(items.reduce((a, i) => a + ('ms' in i ? i.ms : 0), 0))}`;
  });
  const failed = $derived(calls.filter((c) => c.result && !c.result.ok && !c.result.view?.skipped && !c.result.view?.refused && c.call.name !== 'finish').length);
  const ms = $derived(items.reduce((a, i) => a + ('call' in i ? (i.result?.ms ?? 0) : i.ms), 0));
</script>

<div class="steps">
  {#if many}
    <button onclick={() => (all = !all)} aria-expanded={all} title={done ? `${calls.length} steps${failed ? `, ${failed} of them failed` : ''}, ${span(Math.max(1000, ms))} of work` : undefined}>
      {#if done}<span class="sum cut">{sum}</span>{:else}<span class="sum">{all ? 'All steps so far' : `${items.length - 3} earlier steps`}</span>{/if}
      <span class="c" class:open={all}><Icon name="right" size={12} /></span>
    </button>
  {/if}
  {#each shown as c (c.id)}{#if 'call' in c}<Step call={c.call} result={c.result} seen={c.seen} />{:else}<Thought text={c.thought} ms={c.ms} row />{/if}{/each}
</div>

<style>
  .steps > button { display: flex; align-items: center; gap: 6px; min-height: 26px; color: var(--soft); max-width: 100%; }
  .steps > button:hover { color: var(--text); }
  .c { display: grid; transition: transform 0.14s; color: var(--faint); flex: none; } .c.open { transform: rotate(90deg); }
</style>
