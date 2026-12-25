<script lang="ts">
  import { tick } from 'svelte';
  import { esc, highlightLines, language } from '../lib/md';
  import type { Note } from '../lib/types';
  import { changed, mark, pairs } from '../lib/words';
  import Icon from './Icon.svelte';
  interface Review { notes: Note[]; draft: Note | null; write: (n: Omit<Note, 'file'>) => void; save: () => void; cancel: () => void; remove: (id: string) => void }
  /** With `review`, lines can be commented on. */
  let { patch, limit = 400, review, wrap = false }: { patch: string; limit?: number; review?: Review; wrap?: boolean } = $props();
  let all = $state(false);
  let width = $state(0);
  type Line = { kind: string; a: number | string; b: number | string; text: string };
  const lines = $derived.by(() => {
    const out: Line[] = [];
    let a = 0, b = 0;
    for (const l of patch.split('\n')) {
      const h = l.match(/^@@ -(\d+)(?:,\d+)? \+(\d+)/);
      if (h) {
        a = +h[1];
        b = +h[2];
        if (out.length) out.push({ kind: 'gap', a: '', b: '', text: '' });
      } else if (!a && !b) continue;
      else if (l.startsWith('+')) out.push({ kind: 'add', a: '', b: b++, text: l.slice(1) });
      else if (l.startsWith('-')) out.push({ kind: 'del', a: a++, b: '', text: l.slice(1) });
      else if (l.startsWith(' ')) out.push({ kind: '', a: a++, b: b++, text: l.slice(1) });
    }
    return out;
  });
  /** The colours of the code, for each line. A file is read twice, as it was and as it is. */
  const colours = $derived.by(() => {
    const lang = language(patch.match(/^\+\+\+ (?:b\/)?(.*?)\s*$/m)?.[1]?.replace(/^\/dev\/null$/, '') || patch.match(/^--- (?:a\/)?(.*?)\s*$/m)?.[1] || '');
    const out: string[] = [];
    if (!lang || patch.length > 400_000 || lines.length > 4000) return out;
    for (let from = 0; from < lines.length; ) {
      let to = lines.findIndex((l, i) => i > from && l.kind === 'gap');
      if (to < 0) to = lines.length;
      for (const skip of ['add', 'del']) {
        const own = lines.slice(from, to).map((l, i) => ({ l, i: i + from })).filter((x) => x.l.kind !== skip && x.l.kind !== 'gap');
        const html = highlightLines(own.map((x) => x.l.text).join('\n'), lang);
        own.forEach((x, k) => (out[x.i] = html[k]));
      }
      from = to;
    }
    return out;
  });
  /** Lines as HTML, with the words marked that differ between a removed line and the one that took its place. */
  const marked = $derived.by(() => {
    const out = [...colours];
    if (lines.length > 4000) return out;
    for (let i = 0; i < lines.length; i++) {
      if (lines[i].kind !== 'del') continue;
      const from = i;
      while (lines[i]?.kind === 'del') i++;
      const mid = i;
      while (lines[i]?.kind === 'add') i++;
      const text = (a: number, b: number) => lines.slice(a, b).map((l) => l.text);
      for (const [d, a] of pairs(text(from, mid), text(mid, i))) {
        const m = changed(lines[from + d].text, lines[mid + a].text);
        if (m) for (const [k, l] of [[from + d, m.a], [mid + a, m.b]] as const) out[k] = mark(colours[k] ?? esc(lines[k].text), l);
      }
      i--;
    }
    return out;
  });
  /** The line a comment belongs to. Lines move, so the nearest one with the same text counts. -1 when it's gone. */
  function find(n: Note): number {
    let best = -1, far = Infinity;
    if (n.line) for (const [i, l] of lines.entries()) {
      if (l.kind === 'gap' || (l.kind === 'del') !== n.old || l.text !== n.code) continue;
      const d = Math.abs(+(n.old ? l.a : l.b) - n.line);
      if (d < far) ((best = i), (far = d));
    }
    return best;
  }
  const placed = $derived.by(() => {
    const m = new Map<number, Note[]>();
    const editing = review?.draft;
    for (const n of [...(review?.notes ?? []).filter((n) => n.id !== editing?.id), ...(editing ? [editing] : [])]) {
      const i = find(n);
      m.set(i, [...(m.get(i) ?? []), n]);
    }
    return m;
  });
  const shown = $derived(all || Math.max(-1, ...placed.keys()) >= limit ? lines : lines.slice(0, limit));
  const start = (l: Line) => review!.write({ id: crypto.randomUUID(), line: +(l.kind === 'del' ? l.a : l.b), old: l.kind === 'del', code: l.text, text: '' });
  const grab = (n: HTMLTextAreaElement) => void tick().then(() => (n.focus({ preventScroll: true }), n.scrollIntoView({ block: 'nearest' }), n.setSelectionRange(n.value.length, n.value.length)));
  function keys(e: KeyboardEvent) {
    if (e.key === 'Escape') review!.cancel();
    else if (e.key === 'Enter' && !e.shiftKey && !e.isComposing) (e.preventDefault(), review!.save());
    else return;
    e.stopPropagation();
  }
</script>

{#snippet card(n: Note, lost: boolean)}
  <div class="note" style:width="{width}px">
    {#if lost && n.line}<small>On {n.old ? 'removed line' : 'line'} {n.line}, which has changed since: <span class="mono">{n.code.trim()}</span></small>{/if}
    {#if n.id === review!.draft?.id}
      <textarea class="field" rows="2" placeholder={n.line ? 'What should change here?' : 'What should change in this file?'} aria-label="Comment" use:grab bind:value={review!.draft.text} onkeydown={keys}></textarea>
      <div class="acts"><button class="btn small" disabled={!n.text.trim()} onclick={review!.save}>Add comment</button><button class="btn small quiet" onclick={review!.cancel}>Cancel</button></div>
    {:else}
      <div class="said"><p class="grow select">{n.text}</p>
        <button class="icon" aria-label="Edit this comment" title="Edit" onclick={() => review!.write({ ...n })}><Icon name="pencil" size={13} /></button>
        <button class="icon" aria-label="Discard this comment" title="Discard" onclick={() => review!.remove(n.id)}><Icon name="close" size={13} /></button></div>
    {/if}
  </div>
{/snippet}

<div class="diff select" class:wrap class:lit={colours.length > 0} bind:clientWidth={width}>
  <div class="sheet">
    {#each placed.get(-1) ?? [] as n (n.id)}{@render card(n, true)}{/each}
    {#each shown as l, i}
      <div class="l {l.kind}">{#if review && l.kind !== 'gap'}<button class="plus" tabindex="-1" aria-label="Comment on line {l.b || l.a}" title="Comment on this line" onclick={() => start(l)}><Icon name="plus" size={12} /></button>{/if}<span class="n">{l.b || l.a}</span><span class="s">{l.kind === 'add' ? '+' : l.kind === 'del' ? '−' : ''}</span><span class="t">{#if marked[i]}{@html marked[i]}{:else}{l.text || ' '}{/if}</span></div>
      {#each placed.get(i) ?? [] as n (n.id)}{@render card(n, false)}{/each}
    {/each}
  </div>
  {#if lines.length > shown.length}<button class="btn quiet small" onclick={() => (all = true)}>Show {lines.length - shown.length} more lines</button>{/if}
</div>

<style>
  .diff { overflow-x: auto; font: 0.84em/1.6 var(--mono); }
  .sheet { min-width: max-content; padding: 4px 0; }
  .l { display: flex; white-space: pre; padding-right: 14px; position: relative; }
  .n { width: 46px; padding-right: 10px; text-align: right; color: var(--faint); user-select: none; flex: none; }
  .s { width: 15px; user-select: none; flex: none; }
  .add { background: var(--add-wash); } .add .s { color: var(--add); }
  .del { background: var(--del-wash); } .del .s, .diff:not(.lit) .del .t { color: var(--del); }
  .t :global(mark) { color: inherit; border-radius: 3px; padding: 1px 0; -webkit-box-decoration-break: clone; box-decoration-break: clone; } .add .t :global(mark) { background: var(--add-mark); } .del .t :global(mark) { background: var(--del-mark); }
  .wrap .sheet { min-width: 0; } .wrap .t { flex: 1; min-width: 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  .gap { height: 9px; margin: 4px 0; border-top: 1px dashed var(--line-strong); }
  .gap * { display: none; }
  .plus { position: absolute; left: 3px; top: 1px; width: 19px; height: calc(100% - 2px); display: grid; place-items: center; border-radius: 5px; background: var(--button); color: var(--button-text); opacity: 0; user-select: none; }
  .l:hover .plus { opacity: 1; }
  .note { position: sticky; left: 0; padding: 8px 12px 9px 46px; font: 400 calc(var(--fs) * 1)/1.5 var(--sans); white-space: normal; border-block: 1px solid var(--line); background: var(--raise); }
  .said { display: flex; align-items: flex-start; } .said p { margin: 4px 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  .acts { display: flex; gap: 6px; margin-top: 7px; }
  small { display: block; color: var(--faint); margin-bottom: 4px; overflow-wrap: anywhere; }
</style>
