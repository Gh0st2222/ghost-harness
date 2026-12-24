<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { app } from '../lib/store.svelte';
  let { path, wide = false }: { path: string; wide?: boolean } = $props();
  const src = $derived(path.startsWith('data:') ? Promise.resolve(path) : invoke<string>('read_image', { path }));
</script>

{#await src then s}
  <button class="pic" class:wide onclick={() => (app.zoom = { src: s, path: path.startsWith('data:') ? undefined : path })} aria-label="Enlarge picture"><img src={s} alt="" /></button>
{:catch}
  <span class="gone">Picture no longer available</span>
{/await}

<style>
  .pic { display: block; border: 1px solid var(--line); border-radius: 7px; overflow: hidden; max-width: 220px; }
  .pic.wide { max-width: 100%; }
  .pic img { display: block; max-width: 100%; max-height: 150px; object-fit: contain; }
  .pic.wide img { max-height: 380px; }
  .gone { color: var(--faint); }
</style>
