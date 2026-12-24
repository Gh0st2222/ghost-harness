<script lang="ts">
  import { app } from '../lib/store.svelte';
  import { highlight } from '../lib/md';
  import type { Ask } from '../lib/types';
  import Diff from './Diff.svelte';
  let { ask, more }: { ask: Ask; more: number } = $props();
  const question = $derived(ask.kind === 'question');
  const options = $derived<{ label: string; detail?: string }[]>((ask.view?.options ?? []).map((o: any) => (typeof o === 'string' ? { label: o } : o)));
  const many = $derived(!!ask.view?.multiple);
  let picked = $state<string[]>([]);
  let note = $state('');
  let refusing = $state(false);
  let card = $state<HTMLDivElement>();
  $effect(() => { if (document.activeElement?.id !== 'prompt' || !(document.activeElement as HTMLTextAreaElement).value) card?.querySelector<HTMLElement>('[data-first]')?.focus(); });

  const go = (allow: boolean, always = false, text = note.trim()) => app.do('answer', { id: app.meta!.id, ask: ask.id, answer: { allow, always, note: text } });
  function pick(l: string) {
    if (!many) return go(true, false, l + (note.trim() ? `. ${note.trim()}` : ''));
    picked = picked.includes(l) ? picked.filter((x) => x !== l) : [...picked, l];
  }
  const own = () => go(true, false, [picked.join(', '), note.trim()].filter(Boolean).join('. '));
  const grab = (n: HTMLElement) => n.focus();
</script>

<div class="card" role="alertdialog" aria-label={ask.title} bind:this={card}>
  <h3 class="select">{ask.title}</h3>
  {#if ask.reason}<p>{ask.reason}.{more > 0 ? ` ${more} more waiting.` : ''}</p>{/if}
  {#if ask.view?.patch}<div class="box"><Diff patch={ask.view.patch} limit={120} /></div>
  {:else if ask.detail}<pre class="box select">{@html highlight(ask.detail, ask.kind === 'command' ? 'powershell' : undefined)}</pre>{/if}
  {#if question}
    <div class="opts">
      {#each options as o, i}
        <button class="opt" class:on={picked.includes(o.label)} data-first={i === 0 ? '' : undefined} onclick={() => pick(o.label)}><b>{o.label}</b>{#if o.detail}<span>{o.detail}</span>{/if}</button>
      {/each}
    </div>
    <div class="acts">
      <input class="field" placeholder="Or answer in your own words" bind:value={note} onkeydown={(e) => e.key === 'Enter' && note.trim() && own()} />
      {#if note.trim() || picked.length}<button class="btn main" onclick={own}>Answer</button>{/if}
      <button class="btn quiet" onclick={() => go(false)}>Skip</button>
    </div>
  {:else if refusing}
    <div class="acts">
      <input class="field" use:grab placeholder="What should it do instead? (optional)" bind:value={note} onkeydown={(e) => { if (e.key === 'Enter') go(false); if (e.key === 'Escape') { refusing = false; e.stopPropagation(); } }} />
      <button class="btn" onclick={() => go(false)}>Refuse</button>
    </div>
  {:else}
    <div class="acts">
      <button class="btn main" data-first onclick={() => go(true)}>Allow once</button>
      {#if ask.always}<button class="btn" onclick={() => go(true, true)}><span class="cut">{ask.always}</span></button>{/if}
      <button class="btn quiet" onclick={() => (refusing = true)}>Refuse</button>
    </div>
  {/if}
</div>

<style>
  .card { margin-bottom: 10px; padding: 14px 16px 15px; border: 1px solid var(--line-strong); border-radius: 12px; background: var(--float); box-shadow: var(--shadow); animation: rise 0.18s ease-out; }
  @keyframes rise { from { transform: translateY(6px); opacity: 0; } }
  h3 { margin: 0; font-size: 1.07em; font-weight: 650; overflow-wrap: anywhere; }
  p { margin: 2px 0 0; color: var(--soft); }
  .box { margin: 11px 0 0; border: 1px solid var(--line); border-radius: var(--radius); background: var(--side); max-height: 230px; overflow: auto; }
  pre.box { padding: 9px 13px; font: 0.86em/1.6 var(--mono); white-space: pre-wrap; overflow-wrap: anywhere; }
  .acts { display: flex; gap: 8px; margin-top: 13px; flex-wrap: wrap; }
  .acts .field { flex: 1; min-width: 180px; height: 32px; }
  .btn { max-width: 100%; }
  .opts { display: grid; gap: 6px; margin-top: 11px; }
  .opt { padding: 8px 12px; border: 1px solid var(--line-strong); border-radius: var(--radius); }
  .opt:hover, .opt.on { background: var(--hover); border-color: var(--soft); }
  .opt b { font-weight: 600; display: block; } .opt span { color: var(--soft); }
</style>
