<script lang="ts">
  import { invoke } from '@tauri-apps/api/core';
  import { onMount, tick } from 'svelte';
  import { app, modes } from './lib/store.svelte';
  import Chat from './parts/Chat.svelte';
  import Closing from './parts/Closing.svelte';
  import Update from './parts/Update.svelte';
  import Icon from './parts/Icon.svelte';
  import Palette from './parts/Palette.svelte';
  import Plans from './parts/Plans.svelte';
  import Settings from './parts/Settings.svelte';
  import Sidebar from './parts/Sidebar.svelte';
  import Stage from './parts/Stage.svelte';
  import Titlebar from './parts/Titlebar.svelte';

  let wide = $state(+(localStorage.stage ?? 0.46));
  let width = $state(window.innerWidth);
  const narrow = $derived(width < 1000);
  let dragging = $state(false);
  let was = window.innerWidth;
  // Getting narrow puts the session list away, so it doesn't cover the work.
  $effect(() => {
    if (width <= 820 && was > 820) app.sidebar = false;
    was = width;
  });

  onMount(async () => {
    app.sidebar = localStorage.sidebar !== 'off' && window.innerWidth > 820;
    await app.start();
    requestAnimationFrame(() => invoke('ready'));
    setTimeout(() => invoke('ready'), 400);
  });

  function drag(e: PointerEvent) {
    dragging = true;
    const move = (m: PointerEvent) => (wide = Math.min(0.7, Math.max(0.28, (width - m.clientX) / (width - (app.sidebar ? 256 : 0)))));
    const up = () => {
      dragging = false;
      localStorage.stage = wide;
      removeEventListener('pointermove', move);
    };
    addEventListener('pointermove', move);
    addEventListener('pointerup', up, { once: true });
    e.preventDefault();
  }

  /** The browser's own menu offers things like "Reload", which make no sense in an app. It stays where it helps. */
  function menu(e: MouseEvent) {
    const el = e.target as HTMLElement;
    if (!el.closest('input, textarea, img, .xterm') && !getSelection()?.toString()) e.preventDefault();
  }

  /** Where the user clicked last. Ctrl+A stays inside of that. */
  let touched: Element | null = null;
  async function selectAll(e: KeyboardEvent) {
    const on = document.activeElement as HTMLElement | null;
    if (on?.closest('input, textarea, .xterm') || on?.isContentEditable) return;
    // Everything on the window is never what somebody wants.
    e.preventDefault();
    if (!touched?.isConnected) return;
    const box = touched.closest('.md pre, .step pre, .diff, .md, .said, .note, dl') ?? touched.closest('.files > section')?.querySelector('.diff') ?? touched.closest('.step .body, [role="dialog"] main, .chat .scroll .col, .select');
    if (!box) return;
    // A long file shows only its start until somebody wants the rest.
    box.dispatchEvent(new CustomEvent('all'));
    await tick();
    getSelection()?.selectAllChildren(box);
  }
  function keys(e: KeyboardEvent) {
    const c = e.ctrlKey && !e.altKey && !e.shiftKey;
    const hit = (f: () => void) => (e.preventDefault(), f());
    if (e.ctrlKey && !e.altKey && ['+', '=', '-', '0'].includes(e.key)) hit(() => app.textSize(e.key === '0' ? 0 : e.key === '-' ? -1 : 1));
    else if (c && e.key === 'a') selectAll(e);
    else if (c && e.key === 'k') hit(() => (app.dialog = app.dialog === 'palette' ? null : 'palette'));
    else if (c && e.key === ',') hit(() => (app.dialog = 'settings'));
    else if (c && e.key === 'n') hit(() => ((app.dialog = null), app.home_()));
    else if (c && e.key === 'b') hit(() => toggleSide());
    else if (c && e.key === 'j') hit(() => app.meta && app.showStage(app.stage ? null : 'changes'));
    else if (e.key === 'Tab' && e.shiftKey && !app.dialog && app.meta && document.activeElement?.id === 'prompt')
      hit(() => app.change({ mode: modes[(modes.findIndex((m) => m.id === app.meta!.mode) + 1) % 3].id }));
    else if (e.key === 'Escape' && app.plans) hit(() => (app.plans = false));
    else if (e.key === 'Escape' && app.dialog) hit(() => (app.dialog = null));
    else if (c && (e.key === 'r' || e.key === 'p' || e.key === 'f' && !app.meta)) e.preventDefault();
  }
  function toggleSide() {
    app.sidebar = !app.sidebar;
    localStorage.sidebar = app.sidebar ? 'on' : 'off';
  }
</script>

<svelte:window onkeydowncapture={(e) => { if (!app.zoom) return; const by = { Escape: 0, ArrowLeft: -1, ArrowRight: 1 }[e.key]; if (by == null) return; e.stopPropagation(); e.preventDefault(); if (by) app.zoomOn(by); else app.zoom = null; }} onpointerdowncapture={(e) => (touched = e.target as Element)} oncontextmenu={menu} onkeydown={keys} bind:innerWidth={width} />

{#if app.ready}
  <div class="shell" class:narrow class:dragging style:--wide={wide}>
    {#if app.sidebar}
      <Sidebar {narrow} />
      {#if narrow}<button class="veil" aria-label="Close the session list" onclick={toggleSide}></button>{/if}
    {/if}
    <div class="work">
      <Titlebar {toggleSide} />
      {#if !app.services.some((s) => s.id === 'ghostpro' && s.connected)}
        <div class="promo" aria-label="Ghost Pro">
          <span class="spark" aria-hidden="true"><Icon name="bolt" size={14} /></span>
          <span class="copy"><b>Ghost Pro</b> — DeepSeek V4.1 Flash 1214 included, about $110+ of AI a month, from $20.</span>
          <button class="btn main small" onclick={() => (app.plans = true)}>See plans</button>
        </div>
      {/if}
      <div class="panes">
        <Chat />
        {#if app.stage && app.meta}
          <!-- svelte-ignore a11y_no_static_element_interactions -->
          {#if !narrow}<div class="grip" onpointerdown={drag}></div>{/if}
          <Stage />
        {/if}
      </div>
    </div>
  </div>
  {#if app.dialog === 'settings'}<Settings />{/if}
  {#if app.dialog === 'palette'}<Palette {toggleSide} />{/if}
  {#if app.dialog === 'closing'}<Closing />{/if}
  {#if app.dialog === 'update'}<Update />{/if}
{/if}
{#if app.plans}<Plans />{/if}
{#if app.zoom}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="zoom" onclick={(e) => (e.target as HTMLElement).tagName !== 'IMG' && (app.zoom = null)}>
    <img src={app.zoom.src} alt="" />
    <div>
      {#if app.zoom.around && app.zoom.around.length > 1}
        {@const at = app.zoom.around.indexOf(app.zoom.path ?? '')}
        <button class="btn small" aria-label="Previous picture" title="Previous (left arrow)" disabled={at <= 0} onclick={() => app.zoomOn(-1)}><Icon name="left" size={14} /></button>
        <span>{at + 1} of {app.zoom.around.length}</span>
        <button class="btn small" aria-label="Next picture" title="Next (right arrow)" disabled={at + 1 >= app.zoom.around.length} onclick={() => app.zoomOn(1)}><Icon name="right" size={14} /></button>
      {/if}
      {#if app.zoom.path}<button class="btn small" onclick={() => app.do('open_path', { path: app.zoom!.path })}>Show in folder</button>{/if}
      <button class="btn small" onclick={() => (app.zoom = null)}>Close</button>
    </div>
  </div>
{/if}
{#if app.toast}
  <div class="toast" class:bad={app.toast.bad} role="status">
    <span class="select">{app.toast.text}</span>
    <button class="icon" aria-label="Dismiss" onclick={() => (app.toast = null)}><Icon name="close" size={14} /></button>
  </div>
{/if}

<style>
  .shell { display: flex; height: 100%; }
  .work { flex: 1; min-width: 0; display: flex; flex-direction: column; background: var(--bg); }
  .promo { display: flex; align-items: center; gap: 10px; flex: none; margin: 10px 12px 0; padding: 6px 6px 6px 9px; border: 1px solid var(--line-strong); border-radius: 12px; background: linear-gradient(90deg, var(--light-wash), transparent 72%), var(--raise); }
  .promo .spark { width: 25px; height: 25px; border-radius: 7px; display: grid; place-items: center; flex: none; background: var(--light); color: var(--side); }
  .promo .copy { flex: 1; min-width: 0; color: var(--soft); font-size: 0.93em; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .promo .copy b { color: var(--text); font-weight: 600; }
  .promo .btn { height: 28px; padding: 0 11px; }
  .panes { flex: 1; min-height: 0; display: flex; position: relative; }
  .panes > :global(.chat) { flex: 1; min-width: 0; }
  .panes > :global(.stage) { width: calc(var(--wide) * 100%); flex: none; }
  .narrow .panes > :global(.stage) { position: absolute; inset: 0; width: 100%; z-index: 5; }
  .grip { width: 7px; margin: 0 -3px; z-index: 6; cursor: col-resize; flex: none; }
  .grip:hover, .dragging .grip { background: linear-gradient(90deg, transparent 3px, var(--line-strong) 3px 4px, transparent 4px); }
  .dragging { cursor: col-resize; }
  .veil { position: fixed; inset: 0; z-index: 19; background: rgb(0 0 0 / 0.4); }
  .zoom { position: fixed; inset: 0; z-index: 90; display: flex; flex-direction: column; align-items: center; justify-content: center; gap: 14px; padding: 28px; background: rgb(0 0 0 / 0.82); }
  .zoom img { min-height: 0; max-width: 100%; border-radius: 6px; } .zoom div { display: flex; align-items: center; gap: 8px; } .zoom span { min-width: 62px; text-align: center; color: #cfd6d3; font-variant-numeric: tabular-nums; } .zoom .btn { background: var(--float); }
  .toast { position: fixed; left: 50%; top: 50px; transform: translateX(-50%); z-index: 80; display: flex; align-items: flex-start; gap: 8px; max-width: min(620px, calc(100vw - 32px)); padding: 7px 7px 7px 15px; background: var(--float); border: 1px solid var(--line-strong); border-radius: 10px; box-shadow: var(--shadow); }
  .toast span { padding: 4px 0; overflow-wrap: anywhere; }
  .toast.bad { border-color: var(--danger); }
</style>
