<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { app } from '../lib/store.svelte';
  /** `around` are the pictures one can go on to when it's large. */
  let { path, wide = false, tile = false, around, name = '' }: { path: string; wide?: boolean; tile?: boolean; around?: string[]; name?: string } = $props();
  const src = $derived(path.startsWith('data:') ? Promise.resolve(path) : invoke<string>('read_image', { path }));
</script>

{#await src}{#if tile}<span class="tile"></span>{/if}{:then s}
  <button class="pic" class:wide class:tile onclick={() => (app.zoom = { src: s, path: path.startsWith('data:') ? undefined : path, around })} aria-label={name ? `Enlarge picture: ${name}` : 'Enlarge picture'}><img src={s} alt="" /></button>
{:catch}
  <span class="gone" class:tile>Picture no longer available</span>
{/await}

<style>
  .pic { display: block; border: 1px solid var(--line); border-radius: 7px; overflow: hidden; max-width: 220px; }
  .pic.wide { max-width: 100%; }
  .pic img { display: block; max-width: 100%; max-height: 150px; object-fit: contain; }
  .pic.wide img { max-height: 380px; }
  .gone { color: var(--faint); }
  .tile { display: grid; place-items: center; width: 100%; max-width: none; aspect-ratio: 16 / 10; padding: 0; border: 1px solid var(--line); border-radius: 7px; overflow: hidden; background: var(--side); text-align: center; }
  .pic.tile { cursor: zoom-in; } .pic.tile:hover { border-color: var(--faint); }
  .pic.tile img { width: 100%; height: 100%; max-height: none; min-height: 0; }
</style>
