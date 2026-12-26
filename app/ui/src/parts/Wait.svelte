<script lang="ts">
  import { app } from '../lib/store.svelte';
  /** Says why a button is grey while Ghost works, and offers the way out. */
  const live = $derived(app.now);
</script>

{#if live.running}
  <p class="wait" role="note"><span class="grow">Ghost is working. This is possible when it stops{live.winding ? ', at the next safe point' : ''}.</span>
    {#if !live.winding}<button class="btn small quiet" title="Ghost finishes the piece it is on, leaves it working and then stops" onclick={() => app.do('wind_down', { id: app.meta!.id, on: true })}>Stop when safe</button>{/if}</p>
{/if}

<style>
  .wait { display: flex; align-items: center; gap: 8px; margin: 8px 0 0; min-height: 28px; color: var(--faint); font-size: 0.93em; text-wrap: pretty; }
  .btn { flex: none; }
</style>
