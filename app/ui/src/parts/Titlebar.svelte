<script lang="ts">
  import { getCurrentWindow } from '@tauri-apps/api/window';
  import { app, base, home } from '../lib/store.svelte';
  import Icon from './Icon.svelte';
  let { toggleSide }: { toggleSide: () => void } = $props();
  const w = getCurrentWindow();
  let full = $state(false);
  $effect(() => {
    const see = async () => (full = await w.isMaximized());
    see();
    addEventListener('resize', see);
    return () => removeEventListener('resize', see);
  });
</script>

<header data-tauri-drag-region>
  {#if !app.sidebar}
    <button class="icon" onclick={toggleSide} aria-label="Show sessions" title="Show sessions (Ctrl+B)"><Icon name="side" /></button>
    <button class="icon" onclick={() => app.home_()} aria-label="New session" title="New session (Ctrl+N)"><Icon name="plus" /></button>
  {/if}
  {#if app.meta}
    <div class="name" data-tauri-drag-region>
      <span class="cut" data-tauri-drag-region>{app.meta.title}</span>
      <button class="mono cut" title="Open {app.meta.project}" onclick={() => app.do('open_path', { path: app.meta!.project })}>{base(home(app.meta))}</button>
      {#if app.meta.copy}<span class="copy mono cut" title="This session works in its own copy, on the branch {app.meta.copy.branch}"><Icon name="branch" size={12} />{app.meta.copy.branch}</span>{/if}
    </div>
  {/if}
  <div class="grow" data-tauri-drag-region></div>
  {#if !app.sidebar && !app.hasPro}<button class="pill quiet" title="DeepSeek V4.1 Flash 1214 included, from $20" onclick={() => (app.plans = true)}><Icon name="bolt" size={13} />Ghost Pro</button>{/if}
  {#if app.update.found}{@const u = app.update}
    <button class="pill" class:bad={u.error} onclick={() => (app.dialog = 'update')}><Icon name={u.error ? 'warn' : 'down'} size={13} />{u.doing === 'loading' ? `Downloading ${Math.round((100 * u.done) / (u.found!.size || 1))}%` : u.doing === 'waiting' ? 'Updates at a safe point' : u.error ? 'The update didn’t work' : `Update to ${u.found!.version}`}</button>
  {/if}
  {#if app.meta}
    <button class="icon" class:on={app.stage} onclick={() => app.showStage(app.stage ? null : 'changes')} aria-label="Side pane" title="Side pane (Ctrl+J)"><Icon name="stage" /></button>
  {/if}
  <div class="ctl">
    <button aria-label="Minimize" onclick={() => w.minimize()}><Icon name="min" /></button>
    <button aria-label={full ? 'Restore' : 'Maximize'} onclick={() => w.toggleMaximize()}><Icon name={full ? 'restore' : 'max'} /></button>
    <button aria-label="Close" class="x" onclick={() => w.close()}><Icon name="close" /></button>
  </div>
</header>

<style>
  header { display: flex; align-items: center; gap: 2px; height: 42px; padding-left: 10px; flex: none; }
  .name { display: flex; align-items: baseline; gap: 10px; min-width: 0; padding: 0 8px; }
  .name > span:first-child { font-weight: 600; }
  .copy { color: var(--faint); min-width: 40px; max-width: 260px; }
  .copy :global(svg) { vertical-align: -1px; margin-right: 5px; }
  .name button { color: var(--faint); flex: none; max-width: 180px; }
  .name button:hover { color: var(--text); }
  .pill { display: flex; align-items: center; gap: 6px; height: 26px; padding: 0 11px 0 8px; margin-right: 6px; border-radius: 13px; flex: none; background: var(--light); color: #0d1f19; font-weight: 600; font-size: 0.93em; }
  :global([data-theme='paper']) .pill { color: #fff; } .pill:hover { filter: brightness(1.07); }
  .pill.quiet { background: none; border: 1px solid var(--line-strong); color: var(--soft); } .pill.quiet:hover { color: var(--text); } .pill.bad { background: none; border: 1px solid var(--warn); color: var(--warn); }
  .ctl { display: flex; align-self: stretch; margin-left: 6px; }
  .ctl button { width: 44px; display: grid; place-items: center; color: var(--soft); }
  .ctl button:hover { background: var(--hover); color: var(--text); }
  .ctl .x:hover { background: #c42b1c; color: #fff; }
</style>
