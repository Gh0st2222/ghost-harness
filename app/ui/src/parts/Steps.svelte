<script lang="ts">
  import type { Call, ToolEntry } from '../lib/types';
  import Icon from './Icon.svelte';
  import Step from './Step.svelte';
  let { calls, done }: { calls: { call: Call; result?: ToolEntry; seen?: string }[]; done: boolean } = $props();
  let all = $state(false);
  const many = $derived(calls.length > 6);
  // Finished work folds to one line, except for what Ghost noted and what it wants to be measured by. Running work shows its newest steps.
  const shown = $derived(all || !many ? calls : done ? calls.filter((c) => (c.call.name === 'remember' || (c.call.name === 'plan' && c.result?.view)) && c.result?.ok) : calls.slice(-5));
  const sum = $derived.by(() => {
    const n = (f: (c: (typeof calls)[0]) => boolean) => calls.filter(f).length;
    const files = new Set(calls.filter((c) => (c.call.name === 'edit' || c.call.name === 'write') && c.result?.ok).map((c) => c.result!.view?.path)).size;
    const bits = [
      [n((c) => ['read', 'grep', 'glob'].includes(c.call.name)), 'look at files', 'looks at files'],
      [files, 'file edited', 'files edited'],
      [n((c) => c.call.name === 'shell'), 'command', 'commands'],
      [n((c) => c.call.name === 'browser'), 'browser step', 'browser steps'],
      [n((c) => c.call.name === 'screen'), 'window step', 'window steps'],
    ] as [number, string, string][];
    return bits.filter((b) => b[0]).map((b) => `${b[0]} ${b[0] === 1 ? b[1] : b[2]}`).join(', ');
  });
</script>

<div class="steps">
  {#if many}
    <button onclick={() => (all = !all)} aria-expanded={all}>
      <span class="c" class:open={all}><Icon name="right" size={13} /></span>
      {done || all ? `${calls.length} steps` : `${calls.length - 5} earlier steps`}{#if sum && done}<span class="sum cut">{sum}</span>{/if}
    </button>
  {/if}
  {#each shown as c (c.call.id)}<Step call={c.call} result={c.result} seen={c.seen} />{/each}
</div>

<style>
  button { display: flex; align-items: center; gap: 8px; min-height: 29px; color: var(--soft); max-width: 100%; }
  button:hover { color: var(--text); }
  .c { display: grid; transition: transform 0.14s; color: var(--faint); width: 15px; place-items: center; flex: none; } .c.open { transform: rotate(90deg); }
  .sum { color: var(--faint); }
</style>
