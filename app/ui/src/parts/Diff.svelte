<script lang="ts">
  import { tick } from 'svelte';
  import { esc, highlightLines, language } from '../lib/md';
  import type { Note } from '../lib/types';
  import { app } from '../lib/store.svelte';
  import { changed, LONG, mark, pairs, parts, type Range } from '../lib/words';
  import Icon from './Icon.svelte';
  interface Review { notes: Note[]; draft: Note | null; write: (n: Omit<Note, 'file'>) => void; save: () => void; cancel: () => void; remove: (id: string) => void }
  /** With `review`, lines can be commented on. With `read`, the lines between the changes can be shown. */
  let { patch, limit = 400, review, wrap = true, read }: { patch: string; limit?: number; review?: Review; wrap?: boolean; read?: (blob: string) => Promise<string> } = $props();
  let all = $state(false);
  let width = $state(0);
  type Line = { kind: string; a: number | string; b: number | string; text: string; /** For a gap: its name, and the lines it still hides, or -1 when nobody knows yet. */ gap?: number; hides?: number };
  /** The file as it is now, once somebody wants to see more of it. */
  let file = $state.raw<{ blob: string; lines: string[] } | null>(null);
  const blob = $derived(read && !/^\+\+\+ \/dev\/null/m.test(patch) && !/^--- \/dev\/null/m.test(patch) ? (patch.match(/^index \w+\.\.(\w+)/m)?.[1] ?? '') : '');
  /** How many lines of each gap were asked for, from both of its ends. */
  let wanted = $state<Record<number, number>>({});
  const STEP = 20;
  async function more(gap: number, hides: number) {
    if (file?.blob !== blob) {
      try {
        const text = await read!(blob);
        const l = text.split('\n');
        if (l.at(-1) === '') l.pop();
        // What was opened belongs to the state of the file before.
        if (file) wanted = {};
        file = { blob, lines: l.map((x) => x.replace(/\r$/, '')) };
      } catch (e) {
        return app.say(String(e), true);
      }
    }
    // A short gap opens at once.
    wanted[gap] = hides >= 0 && hides <= STEP * 3 ? hides : (wanted[gap] ?? 0) + STEP;
  }
  const lines = $derived.by(() => {
    const out: Line[] = [];
    let a = 0, b = 0, n = 0;
    const all = file?.blob === blob ? file.lines : null;
    /** The lines from `b` to before `to` that the patch leaves out. At the start and the end of the file they only open from one side. */
    const gap = (to: number) => {
      const name = n++, size = to - b, off = a - b, first = b === 1, end = to === Infinity;
      if (size <= 0) return;
      if (!blob) return void (out.length && !end && out.push({ kind: 'gap', a: '', b: '', text: '' }));
      const last = end ? (all ? all.length + 1 : Infinity) : to;
      const ask = all ? (wanted[name] ?? 0) : 0;
      const row = (k: number): Line => ({ kind: '', a: k + off, b: k, text: all![k - 1] ?? '' });
      const head = first ? b : Math.min(last, b + ask), tail = end ? last : Math.max(head, last - ask);
      for (let k = b; k < head; k++) out.push(row(k));
      if (tail > head) out.push({ kind: 'gap', a: '', b: '', text: '', gap: name, hides: tail === Infinity ? -1 : tail - head });
      if (tail < Infinity) for (let k = tail; k < last; k++) out.push(row(k));
    };
    /** Unchanged lines at the end of the patch. Fewer than three mean the file ends there. */
    let calm = 0;
    for (const l of patch.split('\n')) {
      const h = l.match(/^@@ -(\d+)(?:,\d+)? \+(\d+)/);
      if (h) {
        // An empty side counts from the line before.
        const to = +h[2] + (/ \+\d+,0 /.test(l) ? 1 : 0);
        if (!b) a = b = 1;
        gap(to);
        a = +h[1] + (/^@@ -\d+,0 /.test(l) ? 1 : 0);
        b = to;
      } else if (!a && !b) continue;
      else if (l.startsWith('+')) (out.push({ kind: 'add', a: '', b: b++, text: l.slice(1) }), (calm = 0));
      else if (l.startsWith('-')) (out.push({ kind: 'del', a: a++, b: '', text: l.slice(1) }), (calm = 0));
      else if (l.startsWith(' ')) (out.push({ kind: '', a: a++, b: b++, text: l.slice(1) }), calm++);
      else if (l.startsWith('\\')) calm = -1e9;
    }
    if (calm > 2 && blob) gap(Infinity);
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
  /** The parts to show of lines that go on for pages, unless the user opened them. */
  let whole = $state<Record<string, boolean>>({});
  const name = (l: Line) => l.kind + (l.kind === 'del' ? l.a : l.b);
  const cuts = $derived.by(() => {
    const out: { html: string; skips: number }[][] = [];
    for (const [i, l] of lines.entries()) {
      if (l.text.length <= LONG || whole[name(l)]) continue;
      const own = differ[i] ?? [], rows: { html: string; skips: number }[] = [];
      let at = 0;
      for (const [from, to] of parts(l.text, own)) {
        rows.push({ skips: from - at, html: mark(esc(l.text.slice(from, to)), own.filter((r) => r[1] > from && r[0] < to).map((r) => [Math.max(0, r[0] - from), r[1] - from] as Range)) });
        at = to;
      }
      rows.push({ skips: l.text.length - at, html: '' });
      out[i] = rows;
    }
    return out;
  });
  /** Where the next rows of a wrapped line start: below its text, a little further in. */
  function hang(text: string): string {
    const lead = text.match(/^[\t ]*/)![0];
    let n = 0;
    for (const c of lead) n += c === '\t' ? 4 - (n % 4) : 1;
    // Tab stops only fall into place on multiples of four.
    n = Math.min(24, lead.includes('\t') ? Math.ceil(n / 4) * 4 + 4 : n + 2);
    return `padding-left:${n}ch;text-indent:-${n}ch`;
  }
  /** The words that differ between a removed line and the one that took its place. */
  const differ = $derived.by(() => {
    const out: Range[][] = [];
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
        if (m) ((out[from + d] = m.a), (out[mid + a] = m.b));
      }
      i--;
    }
    return out;
  });
  /** Lines as HTML, with those words marked. */
  const marked = $derived.by(() => {
    const out = [...colours];
    differ.forEach((l, i) => (out[i] = mark(colours[i] ?? esc(lines[i].text), l)));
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
  /** Ctrl+A wants the whole file, not only the lines shown so far. */
  const opens = (n: HTMLElement) => n.addEventListener('all', () => (all = true));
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

<div class="diff select" class:wrap class:lit={colours.length > 0} bind:clientWidth={width} use:opens>
  <div class="sheet">
    {#each placed.get(-1) ?? [] as n (n.id)}{@render card(n, true)}{/each}
    {#each shown as l, i}
      {#if l.gap != null}<button class="between" onclick={() => more(l.gap!, l.hides!)}><span>{l.hides! < 0 ? 'Show what follows' : `${l.hides} unchanged ${l.hides === 1 ? 'line' : 'lines'}`}</span></button>{:else}
      <div class="l {l.kind}">{#if review && l.kind !== 'gap'}<button class="plus" tabindex="-1" aria-label="Comment on line {l.b || l.a}" title="Comment on this line" onclick={() => start(l)}><Icon name="plus" size={12} /></button>{/if}<span class="n">{l.b || l.a}</span><span class="s">{l.kind === 'add' ? '+' : l.kind === 'del' ? '−' : ''}</span><span class="t" style={wrap ? hang(l.text) : undefined}>{#if cuts[i]}{#each cuts[i] as c, k}{#if c.skips}{#if k}<span class="dots">…</span>{/if}<button class="skip" title="Show the whole line" onclick={() => (whole[name(l)] = true)}>{c.skips.toLocaleString('en')} more characters</button>{#if c.html}<span class="dots">…</span>{/if}{/if}{@html c.html}{/each}{:else if marked[i]}{@html marked[i]}{:else}{l.text || ' '}{/if}</span></div>{/if}
      {#each placed.get(i) ?? [] as n (n.id)}{@render card(n, false)}{/each}
    {/each}
  </div>
  {#if lines.length > shown.length}<button class="btn quiet small" onclick={() => (all = true)}>Show {lines.length - shown.length} more lines</button>{/if}
</div>

<style>
  .diff { overflow-x: auto; font: 0.84em/1.6 var(--mono); tab-size: 4; }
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
  .between { display: flex; align-items: center; gap: 10px; width: 100%; height: 24px; padding: 0 14px 0 61px; color: var(--faint); font: 400 0.93em var(--sans); user-select: none; position: sticky; left: 0; }
  .between::before, .between::after { content: ''; flex: 1; border-top: 1px dashed var(--line-strong); } .between::before { flex: 0 0 18px; }
  .between:hover { color: var(--text); background: var(--hover); }
  .skip { padding: 0 7px; margin: 0 3px; border-radius: 5px; background: var(--press); color: var(--soft); font: 400 0.93em/1.5 var(--sans); text-indent: 0; user-select: none; } .skip:hover { color: var(--text); }
  .dots { color: var(--faint); }
  .plus { position: absolute; left: 3px; top: 1px; width: 19px; height: calc(100% - 2px); display: grid; place-items: center; border-radius: 5px; background: var(--button); color: var(--button-text); opacity: 0; user-select: none; }
  .l:hover .plus { opacity: 1; }
  .note { position: sticky; left: 0; padding: 8px 12px 9px 46px; font: 400 calc(var(--fs) * 1)/1.5 var(--sans); white-space: normal; border-block: 1px solid var(--line); background: var(--raise); }
  .said { display: flex; align-items: flex-start; } .said p { margin: 4px 0; white-space: pre-wrap; overflow-wrap: anywhere; }
  .acts { display: flex; gap: 6px; margin-top: 7px; }
  small { display: block; color: var(--faint); margin-bottom: 4px; overflow-wrap: anywhere; }
</style>
