<script lang="ts">
  import { span } from '../lib/store.svelte';
  import Icon from './Icon.svelte';
  /** `row` puts it in line with the steps around it. */
  let { text, ms = 0, live = false, row = false }: { text: string; ms?: number; live?: boolean; row?: boolean } = $props();
  let open = $state(false);
</script>

<div class="t" class:live class:in={row}>
  <button onclick={() => (open = !open)} aria-expanded={open}>{#if row}<span class="i"><Icon name="brain" size={15} /></span>{/if}<span class="w">{live ? 'Thinking' : ms > 1500 ? `Thought for ${span(ms)}` : 'Thought briefly'}</span><span class="c" class:open><Icon name="right" size={12} /></span></button>
  {#if open}<div class="full select">{text.trim()}</div>
  {:else if live}<div class="peek"><div>{text.slice(-420).trim()}</div></div>{/if}
</div>

<style>
  button { display: inline-flex; align-items: center; gap: 5px; min-height: 26px; color: var(--faint); }
  .in button { gap: 8px; } .i { display: grid; flex: none; } .in .c { opacity: 0; } .in button:hover .c, .in .c.open { opacity: 1; } .in .full { margin-left: 23px; }
  button:hover { color: var(--text); }
  .c { display: grid; transition: transform 0.14s; } .c.open { transform: rotate(90deg); }
  .live .w { color: var(--light-text); animation: breathe 2.4s steps(4) infinite; }
  @keyframes breathe { 50% { opacity: 0.5; } }
  .full { white-space: pre-wrap; color: var(--soft); padding: 3px 0 9px 14px; border-left: 1px solid var(--line-strong); margin-bottom: 8px; line-height: 1.6; }
  .peek { height: 44px; display: flex; flex-direction: column; justify-content: flex-end; overflow: hidden; color: var(--faint); line-height: 22px; mask-image: linear-gradient(transparent, #000 80%); }
</style>
